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
        inventory::{
            AdjustInventoryRequest, InventoryItem, InventoryQuery, MovementsQuery, StockMovement,
            UpdateInventoryRequest,
        },
        pagination::{PaginatedResponse, PaginationParams},
    },
    services::inventory_service::{apply_stock_movement, set_stock_quantity},
    AppState,
};

pub async fn list_inventory(
    State(state): State<AppState>,
    user: AuthUser,
    Query(params): Query<InventoryQuery>,
) -> AppResult<Json<PaginatedResponse<InventoryItem>>> {
    if let Some(sid) = params.store_id {
        user.ensure_store_access(sid)?;
    }

    let (page, limit, offset) = PaginationParams {
        page: params.page,
        limit: params.limit,
    }
    .normalized();

    let allowed = user.store_scope();
    let low_stock_only = params.low_stock_only.unwrap_or(false);
    let search_pattern = params
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{s}%"));
    let category = params
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);

    let total: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM stock_levels sl
        INNER JOIN products p ON p.id = sl.product_id
        INNER JOIN stores s ON s.id = sl.store_id
        WHERE ($1::UUID IS NULL OR sl.store_id = $1)
          AND ($2::UUID[] IS NULL OR sl.store_id = ANY($2))
          AND ($3::TEXT IS NULL OR p.category = $3)
          AND ($4::TEXT IS NULL OR p.name ILIKE $4 OR p.sku ILIKE $4 OR s.name ILIKE $4)
          AND (NOT $5::BOOLEAN OR sl.quantity < p.reorder_threshold)
        "#,
    )
    .bind(params.store_id)
    .bind(allowed)
    .bind(&category)
    .bind(&search_pattern)
    .bind(low_stock_only)
    .fetch_one(&state.pool)
    .await?;

    let items = sqlx::query_as::<_, InventoryItem>(
        r#"
        SELECT
            sl.id,
            sl.product_id,
            p.sku,
            p.name AS product_name,
            p.category,
            p.unit_price,
            p.reorder_threshold,
            p.target_stock,
            sl.store_id,
            s.name AS store_name,
            s.location AS store_location,
            sl.quantity,
            (sl.quantity < p.reorder_threshold) AS is_low_stock,
            sl.updated_at
        FROM stock_levels sl
        INNER JOIN products p ON p.id = sl.product_id
        INNER JOIN stores s ON s.id = sl.store_id
        WHERE ($1::UUID IS NULL OR sl.store_id = $1)
          AND ($2::UUID[] IS NULL OR sl.store_id = ANY($2))
          AND ($3::TEXT IS NULL OR p.category = $3)
          AND ($4::TEXT IS NULL OR p.name ILIKE $4 OR p.sku ILIKE $4 OR s.name ILIKE $4)
          AND (NOT $5::BOOLEAN OR sl.quantity < p.reorder_threshold)
        ORDER BY is_low_stock DESC, s.name ASC, p.name ASC
        LIMIT $6 OFFSET $7
        "#,
    )
    .bind(params.store_id)
    .bind(allowed)
    .bind(&category)
    .bind(&search_pattern)
    .bind(low_stock_only)
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(PaginatedResponse::new(items, total, page, limit)))
}

pub async fn get_store_inventory(
    State(state): State<AppState>,
    user: AuthUser,
    Path(store_id): Path<Uuid>,
) -> AppResult<Json<Vec<InventoryItem>>> {
    user.ensure_store_access(store_id)?;

    let store_exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM stores WHERE id = $1)")
        .bind(store_id)
        .fetch_one(&state.pool)
        .await?;
    if !store_exists {
        return Err(AppError::NotFound("Store not found".to_string()));
    }

    let items = sqlx::query_as::<_, InventoryItem>(
        r#"
        SELECT
            sl.id,
            sl.product_id,
            p.sku,
            p.name AS product_name,
            p.category,
            p.unit_price,
            p.reorder_threshold,
            p.target_stock,
            sl.store_id,
            s.name AS store_name,
            s.location AS store_location,
            sl.quantity,
            (sl.quantity < p.reorder_threshold) AS is_low_stock,
            sl.updated_at
        FROM stock_levels sl
        INNER JOIN products p ON p.id = sl.product_id
        INNER JOIN stores s ON s.id = sl.store_id
        WHERE sl.store_id = $1
        ORDER BY is_low_stock DESC, p.name ASC
        "#,
    )
    .bind(store_id)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(items))
}

pub async fn update_inventory(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateInventoryRequest>,
) -> AppResult<Json<InventoryItem>> {
    // Verify store ownership before mutating stock.
    let store_id_opt: Option<Uuid> =
        sqlx::query_scalar("SELECT store_id FROM stock_levels WHERE id = $1")
            .bind(id)
            .fetch_optional(&state.pool)
            .await?;

    let store_id =
        store_id_opt.ok_or_else(|| AppError::NotFound("Inventory record not found".to_string()))?;
    user.ensure_store_access(store_id)?;

    let reference = req.reference.unwrap_or_else(|| "MANUAL-UPDATE".to_string());
    let (updated, _) = set_stock_quantity(
        &state.pool,
        id,
        req.quantity,
        req.movement_type.as_deref(),
        &reference,
        user.id,
    )
    .await?;

    Ok(Json(updated))
}

pub async fn adjust_inventory(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<AdjustInventoryRequest>,
) -> AppResult<(StatusCode, Json<InventoryItem>)> {
    user.ensure_store_access(req.store_id)?;

    let reference = req.reference.unwrap_or_else(|| "STOCK-ADJUSTMENT".to_string());
    let item = apply_stock_movement(
        &state.pool,
        req.product_id,
        req.store_id,
        &req.movement_type,
        req.quantity,
        &reference,
        user.id,
    )
    .await?;

    Ok((StatusCode::OK, Json(item)))
}

pub async fn list_low_stock(
    State(state): State<AppState>,
    user: AuthUser,
    Query(params): Query<InventoryQuery>,
) -> AppResult<Json<Vec<InventoryItem>>> {
    if let Some(sid) = params.store_id {
        user.ensure_store_access(sid)?;
    }
    let allowed = user.store_scope();

    let items = sqlx::query_as::<_, InventoryItem>(
        r#"
        SELECT
            sl.id,
            sl.product_id,
            p.sku,
            p.name AS product_name,
            p.category,
            p.unit_price,
            p.reorder_threshold,
            p.target_stock,
            sl.store_id,
            s.name AS store_name,
            s.location AS store_location,
            sl.quantity,
            TRUE AS is_low_stock,
            sl.updated_at
        FROM stock_levels sl
        INNER JOIN products p ON p.id = sl.product_id
        INNER JOIN stores s ON s.id = sl.store_id
        WHERE sl.quantity < p.reorder_threshold
          AND ($1::UUID IS NULL OR sl.store_id = $1)
          AND ($2::UUID[] IS NULL OR sl.store_id = ANY($2))
        ORDER BY (p.reorder_threshold - sl.quantity) DESC, s.name ASC, p.name ASC
        "#,
    )
    .bind(params.store_id)
    .bind(allowed)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(items))
}

pub async fn list_movements(
    State(state): State<AppState>,
    user: AuthUser,
    Query(params): Query<MovementsQuery>,
) -> AppResult<Json<PaginatedResponse<StockMovement>>> {
    if let Some(sid) = params.store_id {
        user.ensure_store_access(sid)?;
    }
    let allowed = user.store_scope();

    let (page, limit, offset) = PaginationParams {
        page: params.page,
        limit: params.limit,
    }
    .normalized();

    let movement_type = params
        .movement_type
        .as_deref()
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty());

    let total: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM stock_movements sm
        WHERE ($1::UUID IS NULL OR sm.store_id = $1)
          AND ($2::UUID[] IS NULL OR sm.store_id = ANY($2))
          AND ($3::UUID IS NULL OR sm.product_id = $3)
          AND ($4::TEXT IS NULL OR sm.movement_type = $4)
        "#,
    )
    .bind(params.store_id)
    .bind(allowed)
    .bind(params.product_id)
    .bind(&movement_type)
    .fetch_one(&state.pool)
    .await?;

    let items = sqlx::query_as::<_, StockMovement>(
        r#"
        SELECT
            sm.id,
            sm.product_id,
            p.sku,
            p.name AS product_name,
            sm.store_id,
            s.name AS store_name,
            sm.movement_type,
            sm.quantity,
            sm.reference,
            sm.created_by,
            u.name AS created_by_name,
            sm.created_at
        FROM stock_movements sm
        INNER JOIN products p ON p.id = sm.product_id
        INNER JOIN stores s ON s.id = sm.store_id
        LEFT JOIN users u ON u.id = sm.created_by
        WHERE ($1::UUID IS NULL OR sm.store_id = $1)
          AND ($2::UUID[] IS NULL OR sm.store_id = ANY($2))
          AND ($3::UUID IS NULL OR sm.product_id = $3)
          AND ($4::TEXT IS NULL OR sm.movement_type = $4)
        ORDER BY sm.created_at DESC
        LIMIT $5 OFFSET $6
        "#,
    )
    .bind(params.store_id)
    .bind(allowed)
    .bind(params.product_id)
    .bind(&movement_type)
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(PaginatedResponse::new(items, total, page, limit)))
}
