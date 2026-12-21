use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    errors::{AppError, AppResult},
    models::inventory::InventoryItem,
};

pub fn normalize_movement_type(raw: &str) -> AppResult<String> {
    let mt = raw.trim().to_uppercase();
    match mt.as_str() {
        "IN" | "OUT" | "ADJUSTMENT" | "TRANSFER" | "PO_RECEIPT" => Ok(mt),
        _ => Err(AppError::Validation(
            "movement_type must be one of IN, OUT, ADJUSTMENT, TRANSFER, PO_RECEIPT".to_string(),
        )),
    }
}

/// Atomically updates an existing `stock_levels` row to `new_quantity`
/// and records the corresponding entry in `stock_movements`.
pub async fn set_stock_quantity(
    pool: &PgPool,
    stock_level_id: Uuid,
    new_quantity: i32,
    movement_type_opt: Option<&str>,
    reference: &str,
    user_id: Uuid,
) -> AppResult<(InventoryItem, Uuid)> {
    if new_quantity < 0 {
        return Err(AppError::Validation(
            "Stock quantity cannot be negative".to_string(),
        ));
    }

    let mut tx = pool.begin().await?;

    let current: Option<(Uuid, Uuid, i32)> = sqlx::query_as(
        "SELECT product_id, store_id, quantity FROM stock_levels WHERE id = $1 FOR UPDATE",
    )
    .bind(stock_level_id)
    .fetch_optional(&mut *tx)
    .await?;

    let (product_id, store_id, old_qty) =
        current.ok_or_else(|| AppError::NotFound("Inventory record not found".to_string()))?;

    let delta = new_quantity - old_qty;
    let movement_type = match movement_type_opt {
        Some(mt) => normalize_movement_type(mt)?,
        None => {
            if delta > 0 {
                "IN".to_string()
            } else if delta < 0 {
                "OUT".to_string()
            } else {
                "ADJUSTMENT".to_string()
            }
        }
    };

    sqlx::query("UPDATE stock_levels SET quantity = $2, updated_at = NOW() WHERE id = $1")
        .bind(stock_level_id)
        .bind(new_quantity)
        .execute(&mut *tx)
        .await?;

    let movement_qty = if movement_type == "ADJUSTMENT" {
        delta
    } else {
        delta.abs()
    };

    sqlx::query(
        r#"
        INSERT INTO stock_movements (product_id, store_id, movement_type, quantity, reference, created_by)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(product_id)
    .bind(store_id)
    .bind(&movement_type)
    .bind(movement_qty)
    .bind(reference.trim())
    .bind(user_id)
    .execute(&mut *tx)
    .await?;

    let item = fetch_inventory_item_tx(&mut tx, stock_level_id).await?;
    tx.commit().await?;

    Ok((item, store_id))
}

/// Atomically applies a relative stock movement (or upsert) for `(product_id, store_id)`.
pub async fn apply_stock_movement(
    pool: &PgPool,
    product_id: Uuid,
    store_id: Uuid,
    movement_type_raw: &str,
    quantity: i32,
    reference: &str,
    user_id: Uuid,
) -> AppResult<InventoryItem> {
    let movement_type = normalize_movement_type(movement_type_raw)?;

    if quantity == 0 {
        return Err(AppError::Validation(
            "Movement quantity cannot be zero".to_string(),
        ));
    }

    if matches!(movement_type.as_str(), "IN" | "OUT" | "PO_RECEIPT" | "TRANSFER") && quantity < 0 {
        return Err(AppError::Validation(format!(
            "Quantity must be positive for {movement_type} movements"
        )));
    }

    let mut tx = pool.begin().await?;

    // Ensure row exists before locking
    sqlx::query(
        r#"
        INSERT INTO stock_levels (product_id, store_id, quantity)
        VALUES ($1, $2, 0)
        ON CONFLICT (product_id, store_id) DO NOTHING
        "#,
    )
    .bind(product_id)
    .bind(store_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| AppError::from_db_err(e, "Inventory adjustment"))?;

    let (stock_level_id, current_qty): (Uuid, i32) = sqlx::query_as(
        "SELECT id, quantity FROM stock_levels WHERE product_id = $1 AND store_id = $2 FOR UPDATE",
    )
    .bind(product_id)
    .bind(store_id)
    .fetch_one(&mut *tx)
    .await?;

    let new_qty = match movement_type.as_str() {
        "IN" | "PO_RECEIPT" => current_qty
            .checked_add(quantity)
            .ok_or_else(|| AppError::Validation("Stock quantity overflow".to_string()))?,
        "OUT" | "TRANSFER" => current_qty - quantity,
        "ADJUSTMENT" => current_qty
            .checked_add(quantity)
            .ok_or_else(|| AppError::Validation("Stock quantity overflow".to_string()))?,
        _ => unreachable!(),
    };

    if new_qty < 0 {
        return Err(AppError::BadRequest(format!(
            "Insufficient stock: current quantity is {current_qty}, cannot deduct {quantity}"
        )));
    }

    sqlx::query("UPDATE stock_levels SET quantity = $2, updated_at = NOW() WHERE id = $1")
        .bind(stock_level_id)
        .bind(new_qty)
        .execute(&mut *tx)
        .await?;

    sqlx::query(
        r#"
        INSERT INTO stock_movements (product_id, store_id, movement_type, quantity, reference, created_by)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(product_id)
    .bind(store_id)
    .bind(&movement_type)
    .bind(quantity)
    .bind(reference.trim())
    .bind(user_id)
    .execute(&mut *tx)
    .await?;

    let item = fetch_inventory_item_tx(&mut tx, stock_level_id).await?;
    tx.commit().await?;
    Ok(item)
}

async fn fetch_inventory_item_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    stock_level_id: Uuid,
) -> AppResult<InventoryItem> {
    let item = sqlx::query_as::<_, InventoryItem>(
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
        WHERE sl.id = $1
        "#,
    )
    .bind(stock_level_id)
    .fetch_one(&mut **tx)
    .await?;

    Ok(item)
}
