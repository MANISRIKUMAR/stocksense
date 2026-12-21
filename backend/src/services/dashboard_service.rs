use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    errors::AppResult,
    models::dashboard::{
        CategoryInventory, DashboardSummary, MovementTrendPoint, PurchaseOrderTrendPoint,
        StoreLowStockPoint,
    },
};

pub async fn get_dashboard_summary(
    pool: &PgPool,
    allowed_stores: Option<&[Uuid]>,
) -> AppResult<DashboardSummary> {
    let total_products: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM products")
        .fetch_one(pool)
        .await?;

    let total_stores: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM stores WHERE ($1::UUID[] IS NULL OR id = ANY($1))",
    )
    .bind(allowed_stores)
    .fetch_one(pool)
    .await?;

    let total_inventory_units: i64 = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(sl.quantity), 0)::BIGINT
        FROM stock_levels sl
        WHERE ($1::UUID[] IS NULL OR sl.store_id = ANY($1))
        "#,
    )
    .bind(allowed_stores)
    .fetch_one(pool)
    .await?;

    let low_stock_products: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM stock_levels sl
        INNER JOIN products p ON p.id = sl.product_id
        WHERE sl.quantity < p.reorder_threshold
          AND ($1::UUID[] IS NULL OR sl.store_id = ANY($1))
        "#,
    )
    .bind(allowed_stores)
    .fetch_one(pool)
    .await?;

    let pending_purchase_orders: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM purchase_orders po
        WHERE po.status IN ('DRAFT', 'PENDING', 'APPROVED', 'ORDERED')
          AND ($1::UUID[] IS NULL OR po.store_id = ANY($1))
        "#,
    )
    .bind(allowed_stores)
    .fetch_one(pool)
    .await?;

    let pending_replenishment_suggestions: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM replenishment_suggestions rs
        WHERE rs.status = 'PENDING'
          AND ($1::UUID[] IS NULL OR rs.store_id = ANY($1))
        "#,
    )
    .bind(allowed_stores)
    .fetch_one(pool)
    .await?;

    let inventory_valuation: Decimal = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(sl.quantity * p.unit_price), 0)::NUMERIC(14, 2)
        FROM stock_levels sl
        INNER JOIN products p ON p.id = sl.product_id
        WHERE ($1::UUID[] IS NULL OR sl.store_id = ANY($1))
        "#,
    )
    .bind(allowed_stores)
    .fetch_one(pool)
    .await?;

    let inventory_by_category = sqlx::query_as::<_, CategoryInventory>(
        r#"
        SELECT
            p.category,
            COALESCE(SUM(sl.quantity), 0)::BIGINT AS units,
            COALESCE(SUM(sl.quantity * p.unit_price), 0)::NUMERIC(14, 2) AS valuation,
            COUNT(DISTINCT p.id)::BIGINT AS product_count
        FROM products p
        LEFT JOIN stock_levels sl
            ON sl.product_id = p.id
            AND ($1::UUID[] IS NULL OR sl.store_id = ANY($1))
        GROUP BY p.category
        ORDER BY valuation DESC, p.category ASC
        "#,
    )
    .bind(allowed_stores)
    .fetch_all(pool)
    .await?;

    let movement_trends = sqlx::query_as::<_, MovementTrendPoint>(
        r#"
        SELECT
            TO_CHAR(DATE_TRUNC('day', sm.created_at), 'YYYY-MM-DD') AS date,
            COALESCE(SUM(CASE WHEN sm.movement_type IN ('IN', 'PO_RECEIPT') THEN ABS(sm.quantity) ELSE 0 END), 0)::BIGINT AS stock_in,
            COALESCE(SUM(CASE WHEN sm.movement_type IN ('OUT', 'TRANSFER') THEN ABS(sm.quantity) ELSE 0 END), 0)::BIGINT AS stock_out,
            COALESCE(SUM(CASE WHEN sm.movement_type = 'ADJUSTMENT' THEN ABS(sm.quantity) ELSE 0 END), 0)::BIGINT AS adjustments
        FROM stock_movements sm
        WHERE sm.created_at >= NOW() - INTERVAL '30 days'
          AND ($1::UUID[] IS NULL OR sm.store_id = ANY($1))
        GROUP BY DATE_TRUNC('day', sm.created_at)
        ORDER BY DATE_TRUNC('day', sm.created_at) ASC
        "#,
    )
    .bind(allowed_stores)
    .fetch_all(pool)
    .await?;

    let low_stock_by_store = sqlx::query_as::<_, StoreLowStockPoint>(
        r#"
        SELECT
            s.name AS store_name,
            COALESCE(COUNT(*) FILTER (WHERE sl.quantity < p.reorder_threshold), 0)::BIGINT AS low_stock_count,
            COALESCE(SUM(sl.quantity), 0)::BIGINT AS total_units
        FROM stores s
        LEFT JOIN stock_levels sl ON sl.store_id = s.id
        LEFT JOIN products p ON p.id = sl.product_id
        WHERE ($1::UUID[] IS NULL OR s.id = ANY($1))
        GROUP BY s.id, s.name
        ORDER BY s.name ASC
        "#,
    )
    .bind(allowed_stores)
    .fetch_all(pool)
    .await?;

    let purchase_order_trends = sqlx::query_as::<_, PurchaseOrderTrendPoint>(
        r#"
        SELECT
            TO_CHAR(DATE_TRUNC('day', po.created_at), 'YYYY-MM-DD') AS date,
            COUNT(*)::BIGINT AS order_count,
            COALESCE(SUM(po.total_amount), 0)::NUMERIC(14, 2) AS total_amount
        FROM purchase_orders po
        WHERE po.created_at >= NOW() - INTERVAL '30 days'
          AND ($1::UUID[] IS NULL OR po.store_id = ANY($1))
        GROUP BY DATE_TRUNC('day', po.created_at)
        ORDER BY DATE_TRUNC('day', po.created_at) ASC
        "#,
    )
    .bind(allowed_stores)
    .fetch_all(pool)
    .await?;

    Ok(DashboardSummary {
        total_products,
        total_stores,
        total_inventory_units,
        low_stock_products,
        pending_purchase_orders,
        pending_replenishment_suggestions,
        inventory_valuation,
        inventory_by_category,
        movement_trends,
        low_stock_by_store,
        purchase_order_trends,
    })
}
