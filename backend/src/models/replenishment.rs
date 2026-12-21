use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct ReplenishmentSuggestion {
    pub id: Uuid,
    pub product_id: Uuid,
    pub sku: String,
    pub product_name: String,
    pub category: String,
    pub unit_price: Decimal,
    pub store_id: Uuid,
    pub store_name: String,
    pub current_stock: i32,
    pub reorder_threshold: i32,
    pub target_stock: i32,
    pub suggested_quantity: i32,
    pub estimated_cost: Decimal,
    pub status: String,
    pub purchase_order_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct ReplenishmentQuery {
    pub page: Option<i64>,
    pub limit: Option<i64>,
    pub store_id: Option<Uuid>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct GenerateReplenishmentRequest {
    pub store_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
pub struct GenerateReplenishmentResponse {
    pub generated_count: usize,
    pub skipped_duplicates: usize,
    pub evaluated_pairs: usize,
    pub suggestions: Vec<ReplenishmentSuggestion>,
}
