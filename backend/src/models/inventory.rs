use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct InventoryItem {
    pub id: Uuid,
    pub product_id: Uuid,
    pub sku: String,
    pub product_name: String,
    pub category: String,
    pub unit_price: Decimal,
    pub reorder_threshold: i32,
    pub target_stock: i32,
    pub store_id: Uuid,
    pub store_name: String,
    pub store_location: String,
    pub quantity: i32,
    pub is_low_stock: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct StockMovement {
    pub id: Uuid,
    pub product_id: Uuid,
    pub sku: String,
    pub product_name: String,
    pub store_id: Uuid,
    pub store_name: String,
    pub movement_type: String,
    pub quantity: i32,
    pub reference: String,
    pub created_by: Option<Uuid>,
    pub created_by_name: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct InventoryQuery {
    pub page: Option<i64>,
    pub limit: Option<i64>,
    pub store_id: Option<Uuid>,
    pub category: Option<String>,
    pub search: Option<String>,
    pub low_stock_only: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct MovementsQuery {
    pub page: Option<i64>,
    pub limit: Option<i64>,
    pub store_id: Option<Uuid>,
    pub product_id: Option<Uuid>,
    pub movement_type: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateInventoryRequest {
    pub quantity: i32,
    pub movement_type: Option<String>,
    pub reference: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AdjustInventoryRequest {
    pub product_id: Uuid,
    pub store_id: Uuid,
    pub movement_type: String,
    pub quantity: i32,
    pub reference: Option<String>,
}
