use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::{
    errors::{AppError, AppResult},
    middleware::auth::AuthUser,
    models::{
        pagination::{PaginatedResponse, PaginationParams},
        product::{CreateProductRequest, Product, ProductQuery, UpdateProductRequest},
    },
    AppState,
};

pub async fn list_products(
    State(state): State<AppState>,
    _user: AuthUser,
    Query(params): Query<ProductQuery>,
) -> AppResult<Json<PaginatedResponse<Product>>> {
    let (page, limit, offset) = PaginationParams {
        page: params.page,
        limit: params.limit,
    }
    .normalized();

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
        FROM products
        WHERE ($1::TEXT IS NULL OR name ILIKE $1 OR sku ILIKE $1 OR description ILIKE $1)
          AND ($2::TEXT IS NULL OR category = $2)
        "#,
    )
    .bind(&search_pattern)
    .bind(&category)
    .fetch_one(&state.pool)
    .await?;

    // Strict allowlist for ORDER BY columns prevents SQL injection.
    let order_col = match params.sort_by.as_deref() {
        Some("sku") => "sku",
        Some("category") => "category",
        Some("unit_price") => "unit_price",
        Some("reorder_threshold") => "reorder_threshold",
        Some("created_at") => "created_at",
        _ => "name",
    };
    let order_dir = match params.sort_dir.as_deref() {
        Some("desc") | Some("DESC") => "DESC",
        _ => "ASC",
    };

    let query_sql = format!(
        r#"
        SELECT id, sku, name, description, category, unit_price, reorder_threshold, target_stock, created_at, updated_at
        FROM products
        WHERE ($1::TEXT IS NULL OR name ILIKE $1 OR sku ILIKE $1 OR description ILIKE $1)
          AND ($2::TEXT IS NULL OR category = $2)
        ORDER BY {order_col} {order_dir}
        LIMIT $3 OFFSET $4
        "#
    );

    let items = sqlx::query_as::<_, Product>(&query_sql)
        .bind(&search_pattern)
        .bind(&category)
        .bind(limit)
        .bind(offset)
        .fetch_all(&state.pool)
        .await?;

    Ok(Json(PaginatedResponse::new(items, total, page, limit)))
}

pub async fn get_product(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Product>> {
    let product = sqlx::query_as::<_, Product>(
        r#"
        SELECT id, sku, name, description, category, unit_price, reorder_threshold, target_stock, created_at, updated_at
        FROM products
        WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Product not found".to_string()))?;

    Ok(Json(product))
}

pub async fn create_product(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<CreateProductRequest>,
) -> AppResult<(StatusCode, Json<Product>)> {
    user.require_admin()?;

    let sku = req.sku.trim().to_uppercase();
    let name = req.name.trim().to_string();
    let category = req.category.trim().to_string();
    let description = req.description.unwrap_or_default().trim().to_string();

    if sku.is_empty() || sku.len() > 64 {
        return Err(AppError::Validation(
            "SKU is required and must be at most 64 characters".to_string(),
        ));
    }
    if name.is_empty() || name.len() > 200 {
        return Err(AppError::Validation(
            "Product name is required and must be at most 200 characters".to_string(),
        ));
    }
    if category.is_empty() || category.len() > 100 {
        return Err(AppError::Validation(
            "Category is required and must be at most 100 characters".to_string(),
        ));
    }
    if req.unit_price < Decimal::ZERO {
        return Err(AppError::Validation(
            "unit_price cannot be negative".to_string(),
        ));
    }
    if req.reorder_threshold < 0 || req.target_stock < 0 {
        return Err(AppError::Validation(
            "reorder_threshold and target_stock must be non-negative".to_string(),
        ));
    }
    if req.target_stock < req.reorder_threshold {
        return Err(AppError::Validation(
            "target_stock must be greater than or equal to reorder_threshold".to_string(),
        ));
    }

    let mut tx = state.pool.begin().await?;

    let product = sqlx::query_as::<_, Product>(
        r#"
        INSERT INTO products (sku, name, description, category, unit_price, reorder_threshold, target_stock)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING id, sku, name, description, category, unit_price, reorder_threshold, target_stock, created_at, updated_at
        "#,
    )
    .bind(&sku)
    .bind(&name)
    .bind(&description)
    .bind(&category)
    .bind(req.unit_price)
    .bind(req.reorder_threshold)
    .bind(req.target_stock)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| AppError::from_db_err(e, "Create product"))?;

    // Initialize zero-stock level rows across all existing stores for immediate visibility.
    sqlx::query(
        r#"
        INSERT INTO stock_levels (product_id, store_id, quantity)
        SELECT $1, id, 0 FROM stores
        ON CONFLICT (product_id, store_id) DO NOTHING
        "#,
    )
    .bind(product.id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(product)))
}

pub async fn update_product(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateProductRequest>,
) -> AppResult<Json<Product>> {
    user.require_admin()?;

    let existing = sqlx::query_as::<_, Product>(
        r#"
        SELECT id, sku, name, description, category, unit_price, reorder_threshold, target_stock, created_at, updated_at
        FROM products
        WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Product not found".to_string()))?;

    let sku = req
        .sku
        .map(|s| s.trim().to_uppercase())
        .unwrap_or(existing.sku);
    let name = req
        .name
        .map(|s| s.trim().to_string())
        .unwrap_or(existing.name);
    let description = req
        .description
        .map(|s| s.trim().to_string())
        .unwrap_or(existing.description);
    let category = req
        .category
        .map(|s| s.trim().to_string())
        .unwrap_or(existing.category);
    let unit_price = req.unit_price.unwrap_or(existing.unit_price);
    let reorder_threshold = req.reorder_threshold.unwrap_or(existing.reorder_threshold);
    let target_stock = req.target_stock.unwrap_or(existing.target_stock);

    if sku.is_empty() || name.is_empty() || category.is_empty() {
        return Err(AppError::Validation(
            "SKU, name, and category cannot be empty".to_string(),
        ));
    }
    if unit_price < Decimal::ZERO {
        return Err(AppError::Validation(
            "unit_price cannot be negative".to_string(),
        ));
    }
    if reorder_threshold < 0 || target_stock < reorder_threshold {
        return Err(AppError::Validation(
            "target_stock must be >= reorder_threshold >= 0".to_string(),
        ));
    }

    let updated = sqlx::query_as::<_, Product>(
        r#"
        UPDATE products
        SET sku = $2, name = $3, description = $4, category = $5,
            unit_price = $6, reorder_threshold = $7, target_stock = $8, updated_at = NOW()
        WHERE id = $1
        RETURNING id, sku, name, description, category, unit_price, reorder_threshold, target_stock, created_at, updated_at
        "#,
    )
    .bind(id)
    .bind(&sku)
    .bind(&name)
    .bind(&description)
    .bind(&category)
    .bind(unit_price)
    .bind(reorder_threshold)
    .bind(target_stock)
    .fetch_one(&state.pool)
    .await
    .map_err(|e| AppError::from_db_err(e, "Update product"))?;

    Ok(Json(updated))
}

pub async fn delete_product(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    user.require_admin()?;

    let res = sqlx::query("DELETE FROM products WHERE id = $1")
        .bind(id)
        .execute(&state.pool)
        .await
        .map_err(|e| AppError::from_db_err(e, "Delete product"))?;

    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Product not found".to_string()));
    }

    Ok(StatusCode::NO_CONTENT)
}
