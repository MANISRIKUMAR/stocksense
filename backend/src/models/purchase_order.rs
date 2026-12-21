use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

pub const PO_DRAFT: &str = "DRAFT";
pub const PO_PENDING: &str = "PENDING";
pub const PO_APPROVED: &str = "APPROVED";
pub const PO_ORDERED: &str = "ORDERED";
pub const PO_RECEIVED: &str = "RECEIVED";
pub const PO_CANCELLED: &str = "CANCELLED";

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct PurchaseOrderSummary {
    pub id: Uuid,
    pub store_id: Uuid,
    pub store_name: String,
    pub status: String,
    pub total_amount: Decimal,
    pub created_by: Option<Uuid>,
    pub created_by_name: Option<String>,
    pub notes: String,
    pub item_count: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct PurchaseOrderItemView {
    pub id: Uuid,
    pub purchase_order_id: Uuid,
    pub product_id: Uuid,
    pub sku: String,
    pub product_name: String,
    pub quantity: i32,
    pub unit_price: Decimal,
    pub line_total: Decimal,
}

#[derive(Debug, Clone, Serialize)]
pub struct PurchaseOrderDetail {
    pub id: Uuid,
    pub store_id: Uuid,
    pub store_name: String,
    pub status: String,
    pub total_amount: Decimal,
    pub created_by: Option<Uuid>,
    pub created_by_name: Option<String>,
    pub notes: String,
    pub items: Vec<PurchaseOrderItemView>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePurchaseOrderItemInput {
    pub product_id: Uuid,
    pub quantity: i32,
}

#[derive(Debug, Deserialize)]
pub struct CreatePurchaseOrderRequest {
    pub store_id: Uuid,
    pub notes: Option<String>,
    pub items: Vec<CreatePurchaseOrderItemInput>,
}

#[derive(Debug, Deserialize)]
pub struct UpdatePurchaseOrderStatusRequest {
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct PurchaseOrderQuery {
    pub page: Option<i64>,
    pub limit: Option<i64>,
    pub store_id: Option<Uuid>,
    pub status: Option<String>,
}
