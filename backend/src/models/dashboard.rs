use rust_decimal::Decimal;
use serde::Serialize;
use sqlx::FromRow;

#[derive(Debug, Serialize)]
pub struct DashboardSummary {
    pub total_products: i64,
    pub total_stores: i64,
    pub total_inventory_units: i64,
    pub low_stock_products: i64,
    pub pending_purchase_orders: i64,
    pub pending_replenishment_suggestions: i64,
    pub inventory_valuation: Decimal,
    pub inventory_by_category: Vec<CategoryInventory>,
    pub movement_trends: Vec<MovementTrendPoint>,
    pub low_stock_by_store: Vec<StoreLowStockPoint>,
    pub purchase_order_trends: Vec<PurchaseOrderTrendPoint>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CategoryInventory {
    pub category: String,
    pub units: i64,
    pub valuation: Decimal,
    pub product_count: i64,
}

#[derive(Debug, Serialize, FromRow)]
pub struct MovementTrendPoint {
    pub date: String,
    pub stock_in: i64,
    pub stock_out: i64,
    pub adjustments: i64,
}

#[derive(Debug, Serialize, FromRow)]
pub struct StoreLowStockPoint {
    pub store_name: String,
    pub low_stock_count: i64,
    pub total_units: i64,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PurchaseOrderTrendPoint {
    pub date: String,
    pub order_count: i64,
    pub total_amount: Decimal,
}
