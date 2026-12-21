use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use crate::{
    errors::{AppError, AppResult},
    middleware::auth::AuthUser,
    models::store::{CreateStoreRequest, Store, StoreWithStats, UpdateStoreRequest},
    AppState,
};

pub async fn list_stores(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<Vec<StoreWithStats>>> {
    let allowed = user.store_scope();

    let stores = sqlx::query_as::<_, StoreWithStats>(
        r#"
        SELECT
            s.id,
            s.name,
            s.location,
            s.created_at,
            COALESCE(SUM(sl.quantity), 0)::BIGINT AS total_units,
            COUNT(DISTINCT sl.product_id)::BIGINT AS product_count,
            COALESCE(COUNT(*) FILTER (WHERE sl.quantity < p.reorder_threshold), 0)::BIGINT AS low_stock_count
        FROM stores s
        LEFT JOIN stock_levels sl ON sl.store_id = s.id
        LEFT JOIN products p ON p.id = sl.product_id
        WHERE ($1::UUID[] IS NULL OR s.id = ANY($1))
        GROUP BY s.id, s.name, s.location, s.created_at
        ORDER BY s.name ASC
        "#,
    )
    .bind(allowed)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(stores))
}

pub async fn get_store(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<StoreWithStats>> {
    user.ensure_store_access(id)?;

    let store = sqlx::query_as::<_, StoreWithStats>(
        r#"
        SELECT
            s.id,
            s.name,
            s.location,
            s.created_at,
            COALESCE(SUM(sl.quantity), 0)::BIGINT AS total_units,
            COUNT(DISTINCT sl.product_id)::BIGINT AS product_count,
            COALESCE(COUNT(*) FILTER (WHERE sl.quantity < p.reorder_threshold), 0)::BIGINT AS low_stock_count
        FROM stores s
        LEFT JOIN stock_levels sl ON sl.store_id = s.id
        LEFT JOIN products p ON p.id = sl.product_id
        WHERE s.id = $1
        GROUP BY s.id, s.name, s.location, s.created_at
        "#,
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Store not found".to_string()))?;

    Ok(Json(store))
}

pub async fn create_store(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<CreateStoreRequest>,
) -> AppResult<(StatusCode, Json<Store>)> {
    user.require_admin()?;

    let name = req.name.trim().to_string();
    let location = req.location.trim().to_string();

    if name.is_empty() || name.len() > 150 {
        return Err(AppError::Validation(
            "Store name is required and must be at most 150 characters".to_string(),
        ));
    }
    if location.is_empty() || location.len() > 255 {
        return Err(AppError::Validation(
            "Store location is required and must be at most 255 characters".to_string(),
        ));
    }

    let mut tx = state.pool.begin().await?;

    let store = sqlx::query_as::<_, Store>(
        "INSERT INTO stores (name, location) VALUES ($1, $2) RETURNING id, name, location, created_at",
    )
    .bind(&name)
    .bind(&location)
    .fetch_one(&mut *tx)
    .await?;

    // Initialize zero-stock rows for all existing products
    sqlx::query(
        r#"
        INSERT INTO stock_levels (product_id, store_id, quantity)
        SELECT id, $1, 0 FROM products
        ON CONFLICT (product_id, store_id) DO NOTHING
        "#,
    )
    .bind(store.id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(store)))
}

pub async fn update_store(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateStoreRequest>,
) -> AppResult<Json<Store>> {
    user.require_admin()?;

    let existing =
        sqlx::query_as::<_, Store>("SELECT id, name, location, created_at FROM stores WHERE id = $1")
            .bind(id)
            .fetch_optional(&state.pool)
            .await?
            .ok_or_else(|| AppError::NotFound("Store not found".to_string()))?;

    let name = req
        .name
        .map(|s| s.trim().to_string())
        .unwrap_or(existing.name);
    let location = req
        .location
        .map(|s| s.trim().to_string())
        .unwrap_or(existing.location);

    if name.is_empty() || location.is_empty() {
        return Err(AppError::Validation(
            "Store name and location cannot be empty".to_string(),
        ));
    }

    let updated = sqlx::query_as::<_, Store>(
        "UPDATE stores SET name = $2, location = $3 WHERE id = $1 RETURNING id, name, location, created_at",
    )
    .bind(id)
    .bind(&name)
    .bind(&location)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(updated))
}

pub async fn delete_store(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    user.require_admin()?;

    let res = sqlx::query("DELETE FROM stores WHERE id = $1")
        .bind(id)
        .execute(&state.pool)
        .await?;

    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Store not found".to_string()));
    }

    Ok(StatusCode::NO_CONTENT)
}
