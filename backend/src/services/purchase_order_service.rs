use rust_decimal::Decimal;
use sqlx::PgPool;
use std::collections::HashMap;
use uuid::Uuid;

use crate::{
    errors::{AppError, AppResult},
    models::purchase_order::{
        CreatePurchaseOrderRequest, PurchaseOrderDetail, PurchaseOrderItemView, PO_APPROVED,
        PO_CANCELLED, PO_DRAFT, PO_ORDERED, PO_PENDING, PO_RECEIVED,
    },
};

pub fn is_valid_status(status: &str) -> bool {
    matches!(
        status,
        PO_DRAFT | PO_PENDING | PO_APPROVED | PO_ORDERED | PO_RECEIVED | PO_CANCELLED
    )
}

pub fn is_valid_transition(from: &str, to: &str) -> bool {
    match (from, to) {
        (PO_DRAFT, PO_PENDING | PO_CANCELLED) => true,
        (PO_PENDING, PO_APPROVED | PO_CANCELLED) => true,
        (PO_APPROVED, PO_ORDERED | PO_RECEIVED | PO_CANCELLED) => true,
        (PO_ORDERED, PO_RECEIVED | PO_CANCELLED) => true,
        _ => false,
    }
}

pub fn requires_admin_for_status(target_status: &str) -> bool {
    matches!(target_status, PO_APPROVED | PO_ORDERED)
}

pub async fn create_purchase_order(
    pool: &PgPool,
    req: CreatePurchaseOrderRequest,
    created_by: Uuid,
) -> AppResult<PurchaseOrderDetail> {
    if req.items.is_empty() {
        return Err(AppError::Validation(
            "Purchase order must contain at least one item".to_string(),
        ));
    }

    // Aggregate duplicate product rows cleanly and validate quantities
    let mut aggregated: HashMap<Uuid, i32> = HashMap::new();
    for item in &req.items {
        if item.quantity <= 0 {
            return Err(AppError::Validation(
                "Purchase order item quantity must be greater than zero".to_string(),
            ));
        }
        let entry = aggregated.entry(item.product_id).or_insert(0);
        *entry = entry
            .checked_add(item.quantity)
            .ok_or_else(|| AppError::Validation("Quantity overflow".to_string()))?;
    }

    let mut tx = pool.begin().await?;

    // Verify store exists
    let store_exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM stores WHERE id = $1)")
            .bind(req.store_id)
            .fetch_one(&mut *tx)
            .await?;
    if !store_exists {
        return Err(AppError::NotFound("Store not found".to_string()));
    }

    // Fetch authoritative unit prices from the database
    let mut resolved_items: Vec<(Uuid, i32, Decimal)> = Vec::new();
    let mut total_amount = Decimal::ZERO;

    for (product_id, qty) in aggregated {
        let price_opt: Option<Decimal> =
            sqlx::query_scalar("SELECT unit_price FROM products WHERE id = $1")
                .bind(product_id)
                .fetch_optional(&mut *tx)
                .await?;
        let unit_price = price_opt
            .ok_or_else(|| AppError::NotFound(format!("Product {product_id} not found")))?;
        total_amount += unit_price * Decimal::from(qty);
        resolved_items.push((product_id, qty, unit_price));
    }

    let notes = req.notes.unwrap_or_default().trim().to_string();

    let po_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO purchase_orders (store_id, status, total_amount, created_by, notes)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id
        "#,
    )
    .bind(req.store_id)
    .bind(PO_PENDING)
    .bind(total_amount)
    .bind(created_by)
    .bind(&notes)
    .fetch_one(&mut *tx)
    .await?;

    for (product_id, qty, unit_price) in resolved_items {
        sqlx::query(
            r#"
            INSERT INTO purchase_order_items (purchase_order_id, product_id, quantity, unit_price)
            VALUES ($1, $2, $3, $4)
            "#,
        )
        .bind(po_id)
        .bind(product_id)
        .bind(qty)
        .bind(unit_price)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    get_purchase_order_detail(pool, po_id).await
}

pub async fn update_purchase_order_status(
    pool: &PgPool,
    po_id: Uuid,
    target_status_raw: &str,
    actor_id: Uuid,
    actor_is_admin: bool,
) -> AppResult<(PurchaseOrderDetail, Uuid)> {
    let target_status = target_status_raw.trim().to_uppercase();
    if !is_valid_status(&target_status) {
        return Err(AppError::Validation(format!(
            "Invalid purchase order status: {target_status}"
        )));
    }

    if requires_admin_for_status(&target_status) && !actor_is_admin {
        return Err(AppError::Forbidden(format!(
            "Only administrators can set purchase order status to {target_status}"
        )));
    }

    let mut tx = pool.begin().await?;

    let row: Option<(Uuid, String)> =
        sqlx::query_as("SELECT store_id, status FROM purchase_orders WHERE id = $1 FOR UPDATE")
            .bind(po_id)
            .fetch_optional(&mut *tx)
            .await?;

    let (store_id, current_status) =
        row.ok_or_else(|| AppError::NotFound("Purchase order not found".to_string()))?;

    if current_status == target_status {
        tx.commit().await?;
        let detail = get_purchase_order_detail(pool, po_id).await?;
        return Ok((detail, store_id));
    }

    if !is_valid_transition(&current_status, &target_status) {
        return Err(AppError::BadRequest(format!(
            "Cannot transition purchase order from {current_status} to {target_status}"
        )));
    }

    sqlx::query(
        "UPDATE purchase_orders SET status = $2, updated_at = NOW() WHERE id = $1",
    )
    .bind(po_id)
    .bind(&target_status)
    .execute(&mut *tx)
    .await?;

    // When a PO is RECEIVED, atomically credit stock_levels, record PO_RECEIPT movements,
    // and mark matching replenishment suggestions as ORDERED.
    if target_status == PO_RECEIVED {
        let items: Vec<(Uuid, i32)> = sqlx::query_as(
            "SELECT product_id, quantity FROM purchase_order_items WHERE purchase_order_id = $1",
        )
        .bind(po_id)
        .fetch_all(&mut *tx)
        .await?;

        let reference = format!("PO-{}", &po_id.to_string()[..8].to_uppercase());

        for (product_id, qty) in items {
            sqlx::query(
                r#"
                INSERT INTO stock_levels (product_id, store_id, quantity, updated_at)
                VALUES ($1, $2, $3, NOW())
                ON CONFLICT (product_id, store_id)
                DO UPDATE SET
                    quantity = stock_levels.quantity + EXCLUDED.quantity,
                    updated_at = NOW()
                "#,
            )
            .bind(product_id)
            .bind(store_id)
            .bind(qty)
            .execute(&mut *tx)
            .await?;

            sqlx::query(
                r#"
                INSERT INTO stock_movements (product_id, store_id, movement_type, quantity, reference, created_by)
                VALUES ($1, $2, 'PO_RECEIPT', $3, $4, $5)
                "#,
            )
            .bind(product_id)
            .bind(store_id)
            .bind(qty)
            .bind(&reference)
            .bind(actor_id)
            .execute(&mut *tx)
            .await?;

            sqlx::query(
                r#"
                UPDATE replenishment_suggestions
                SET status = 'ORDERED',
                    purchase_order_id = COALESCE(purchase_order_id, $3),
                    updated_at = NOW()
                WHERE product_id = $1 AND store_id = $2 AND status = 'PENDING'
                "#,
            )
            .bind(product_id)
            .bind(store_id)
            .bind(po_id)
            .execute(&mut *tx)
            .await?;
        }
    }

    tx.commit().await?;
    let detail = get_purchase_order_detail(pool, po_id).await?;
    Ok((detail, store_id))
}

pub async fn get_purchase_order_detail(pool: &PgPool, po_id: Uuid) -> AppResult<PurchaseOrderDetail> {
    #[derive(sqlx::FromRow)]
    struct PoHeader {
        id: Uuid,
        store_id: Uuid,
        store_name: String,
        status: String,
        total_amount: Decimal,
        created_by: Option<Uuid>,
        created_by_name: Option<String>,
        notes: String,
        created_at: chrono::DateTime<chrono::Utc>,
        updated_at: chrono::DateTime<chrono::Utc>,
    }

    let header = sqlx::query_as::<_, PoHeader>(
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
            po.created_at,
            po.updated_at
        FROM purchase_orders po
        INNER JOIN stores s ON s.id = po.store_id
        LEFT JOIN users u ON u.id = po.created_by
        WHERE po.id = $1
        "#,
    )
    .bind(po_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Purchase order not found".to_string()))?;

    let items = sqlx::query_as::<_, PurchaseOrderItemView>(
        r#"
        SELECT
            poi.id,
            poi.purchase_order_id,
            poi.product_id,
            p.sku,
            p.name AS product_name,
            poi.quantity,
            poi.unit_price,
            (poi.quantity * poi.unit_price)::NUMERIC(14, 2) AS line_total
        FROM purchase_order_items poi
        INNER JOIN products p ON p.id = poi.product_id
        WHERE poi.purchase_order_id = $1
        ORDER BY p.name ASC
        "#,
    )
    .bind(po_id)
    .fetch_all(pool)
    .await?;

    Ok(PurchaseOrderDetail {
        id: header.id,
        store_id: header.store_id,
        store_name: header.store_name,
        status: header.status,
        total_amount: header.total_amount,
        created_by: header.created_by,
        created_by_name: header.created_by_name,
        notes: header.notes,
        items,
        created_at: header.created_at,
        updated_at: header.updated_at,
    })
}
