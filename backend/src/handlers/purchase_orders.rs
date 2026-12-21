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
            CreatePurchaseOrderRequest, PurchaseOrderDetail, PurchaseOrderQuery,
            PurchaseOrderSummary, UpdatePurchaseOrderStatusRequest,
        },
    },
    services::purchase_order_service::{
        create_purchase_order as create_po_svc, get_purchase_order_detail,
        update_purchase_order_status as update_po_status_svc,
    },
    AppState,
};

pub async fn list_purchase_orders(
    State(state): State<AppState>,
    user: AuthUser,
    Query(params): Query<PurchaseOrderQuery>,
) -> AppResult<Json<PaginatedResponse<PurchaseOrderSummary>>> {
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
        FROM purchase_orders po
        WHERE ($1::UUID IS NULL OR po.store_id = $1)
          AND ($2::UUID[] IS NULL OR po.store_id = ANY($2))
          AND ($3::TEXT IS NULL OR po.status = $3)
        "#,
    )
    .bind(params.store_id)
    .bind(allowed)
    .bind(&status)
    .fetch_one(&state.pool)
    .await?;

    let items = sqlx::query_as::<_, PurchaseOrderSummary>(
        r#"
        SELECT
            po.id,
            po.store_id,
            s.name AS store_name,
            po.status,
            po.total_amount,
            po.created_by,
            u.name AS created_by_name,
            po.notes,
            COUNT(poi.id)::BIGINT AS item_count,
            po.created_at,
            po.updated_at
        FROM purchase_orders po
        INNER JOIN stores s ON s.id = po.store_id
        LEFT JOIN users u ON u.id = po.created_by
        LEFT JOIN purchase_order_items poi ON poi.purchase_order_id = po.id
        WHERE ($1::UUID IS NULL OR po.store_id = $1)
          AND ($2::UUID[] IS NULL OR po.store_id = ANY($2))
          AND ($3::TEXT IS NULL OR po.status = $3)
        GROUP BY po.id, s.name, u.name
        ORDER BY po.created_at DESC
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

pub async fn create_purchase_order(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<CreatePurchaseOrderRequest>,
) -> AppResult<(StatusCode, Json<PurchaseOrderDetail>)> {
    user.ensure_store_access(req.store_id)?;
    let detail = create_po_svc(&state.pool, req, user.id).await?;
    Ok((StatusCode::CREATED, Json(detail)))
}

pub async fn get_purchase_order(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<PurchaseOrderDetail>> {
    let detail = get_purchase_order_detail(&state.pool, id).await?;
    user.ensure_store_access(detail.store_id)?;
    Ok(Json(detail))
}

pub async fn update_purchase_order_status(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdatePurchaseOrderStatusRequest>,
) -> AppResult<Json<PurchaseOrderDetail>> {
    let store_id_opt: Option<Uuid> =
        sqlx::query_scalar("SELECT store_id FROM purchase_orders WHERE id = $1")
            .bind(id)
            .fetch_optional(&state.pool)
            .await?;

    let store_id =
        store_id_opt.ok_or_else(|| AppError::NotFound("Purchase order not found".to_string()))?;
    user.ensure_store_access(store_id)?;

    let (detail, _) =
        update_po_status_svc(&state.pool, id, &req.status, user.id, user.is_admin()).await?;
    Ok(Json(detail))
}
