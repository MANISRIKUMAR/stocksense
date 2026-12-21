use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use crate::{
    errors::{AppError, AppResult},
    middleware::auth::AuthUser,
    models::{
        pagination::{PaginatedResponse, PaginationParams},
        purchase_order::{
            CreatePurchaseOrderItemInput, CreatePurchaseOrderRequest, PurchaseOrderDetail,
        },
        replenishment::{
            GenerateReplenishmentRequest, GenerateReplenishmentResponse, ReplenishmentQuery,
            ReplenishmentSuggestion,
        },
    },
    services::{
        purchase_order_service::create_purchase_order, replenishment_service::generate_suggestions,
    },
    AppState,
};

pub async fn list_suggestions(
    State(state): State<AppState>,
    user: AuthUser,
    Query(params): Query<ReplenishmentQuery>,
) -> AppResult<Json<PaginatedResponse<ReplenishmentSuggestion>>> {
    if let Some(sid) = params.store_id {
        user.ensure_store_access(sid)?;
    }
    let allowed = user.store_scope();
    let (page, limit, offset) = PaginationParams {
        page: params.page,
        limit: params.limit,
    }
    .normalized();

    let status = params
        .status
        .as_deref()
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty());

    let total: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM replenishment_suggestions rs
        WHERE ($1::UUID IS NULL OR rs.store_id = $1)
          AND ($2::UUID[] IS NULL OR rs.store_id = ANY($2))
          AND ($3::TEXT IS NULL OR rs.status = $3)
        "#,
    )
    .bind(params.store_id)
    .bind(allowed)
    .bind(&status)
    .fetch_one(&state.pool)
    .await?;

    let items = sqlx::query_as::<_, ReplenishmentSuggestion>(
        r#"
        SELECT
            rs.id,
            rs.product_id,
            p.sku,
            p.name AS product_name,
            p.category,
            p.unit_price,
            rs.store_id,
            s.name AS store_name,
            rs.current_stock,
            rs.reorder_threshold,
            rs.target_stock,
            rs.suggested_quantity,
            (p.unit_price * rs.suggested_quantity)::NUMERIC(14, 2) AS estimated_cost,
            rs.status,
            rs.purchase_order_id,
            rs.created_at,
            rs.updated_at
        FROM replenishment_suggestions rs
        INNER JOIN products p ON p.id = rs.product_id
        INNER JOIN stores s ON s.id = rs.store_id
        WHERE ($1::UUID IS NULL OR rs.store_id = $1)
          AND ($2::UUID[] IS NULL OR rs.store_id = ANY($2))
          AND ($3::TEXT IS NULL OR rs.status = $3)
        ORDER BY
            CASE rs.status WHEN 'PENDING' THEN 0 WHEN 'ORDERED' THEN 1 ELSE 2 END,
            rs.suggested_quantity DESC,
            rs.updated_at DESC
        LIMIT $4 OFFSET $5
        "#,
    )
    .bind(params.store_id)
    .bind(allowed)
    .bind(&status)
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(PaginatedResponse::new(items, total, page, limit)))
}

pub async fn generate(
    State(state): State<AppState>,
    user: AuthUser,
    req: Option<Json<GenerateReplenishmentRequest>>,
) -> AppResult<Json<GenerateReplenishmentResponse>> {
    let store_filter = req.and_then(|Json(r)| r.store_id);
    if let Some(sid) = store_filter {
        user.ensure_store_access(sid)?;
    }

    let result = generate_suggestions(&state.pool, store_filter, user.store_scope()).await?;
    Ok(Json(result))
}

pub async fn dismiss_suggestion(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    let row: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT store_id, status FROM replenishment_suggestions WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?;

    let (store_id, status) =
        row.ok_or_else(|| AppError::NotFound("Replenishment suggestion not found".to_string()))?;
    user.ensure_store_access(store_id)?;

    if status != "PENDING" {
        return Err(AppError::BadRequest(
            "Only PENDING suggestions can be dismissed".to_string(),
        ));
    }

    sqlx::query(
        "UPDATE replenishment_suggestions SET status = 'DISMISSED', updated_at = NOW() WHERE id = $1",
    )
    .bind(id)
    .execute(&state.pool)
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn convert_suggestion_to_po(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<(StatusCode, Json<PurchaseOrderDetail>)> {
    let row: Option<(Uuid, Uuid, i32, String)> = sqlx::query_as(
        "SELECT product_id, store_id, suggested_quantity, status FROM replenishment_suggestions WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?;

    let (product_id, store_id, suggested_qty, status) =
        row.ok_or_else(|| AppError::NotFound("Replenishment suggestion not found".to_string()))?;
    user.ensure_store_access(store_id)?;

    if status != "PENDING" {
        return Err(AppError::BadRequest(
            "Only PENDING suggestions can be converted to a purchase order".to_string(),
        ));
    }

    let po = create_purchase_order(
        &state.pool,
        CreatePurchaseOrderRequest {
            store_id,
            notes: Some(format!(
                "Auto-created from replenishment suggestion {}",
                &id.to_string()[..8].to_uppercase()
            )),
            items: vec![CreatePurchaseOrderItemInput {
                product_id,
                quantity: suggested_qty,
            }],
        },
        user.id,
    )
    .await?;

    sqlx::query(
        r#"
        UPDATE replenishment_suggestions
        SET status = 'ORDERED', purchase_order_id = $2, updated_at = NOW()
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(po.id)
    .execute(&state.pool)
    .await?;

    Ok((StatusCode::CREATED, Json(po)))
}
