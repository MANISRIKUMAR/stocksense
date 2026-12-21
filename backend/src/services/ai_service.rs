use serde::Serialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    config::Config,
    errors::{AppError, AppResult},
    middleware::auth::AuthUser,
    models::ai::{AiChatResponse, AiStatusResponse},
    services::dashboard_service::get_dashboard_summary,
};

pub fn available_tool_names() -> Vec<String> {
    vec![
        "get_low_stock_products".to_string(),
        "get_store_inventory_rankings".to_string(),
        "get_replenishment_suggestions".to_string(),
        "get_pending_purchase_orders".to_string(),
        "get_inventory_valuation".to_string(),
    ]
}

pub fn get_ai_status(config: &Config) -> AiStatusResponse {
    AiStatusResponse {
        llm_configured: config.ai_enabled(),
        mode: if config.ai_enabled() {
            "llm".to_string()
        } else {
            "rule-based".to_string()
        },
        provider: if config.ai_enabled() {
            config.ai_provider.clone()
        } else {
            "StockSense Validated Rule Engine (Fallback)".to_string()
        },
        model: if config.ai_enabled() {
            Some(config.ai_model.clone())
        } else {
            None
        },
        available_tools: available_tool_names(),
    }
}

#[derive(Serialize, sqlx::FromRow)]
struct LowStockToolRow {
    sku: String,
    product_name: String,
    store_name: String,
    quantity: i32,
    reorder_threshold: i32,
    target_stock: i32,
}

#[derive(Serialize, sqlx::FromRow)]
struct StoreRankingRow {
    store_name: String,
    location: String,
    total_units: i64,
    sku_count: i64,
    valuation: rust_decimal::Decimal,
}

#[derive(Serialize, sqlx::FromRow)]
struct ReplenishmentToolRow {
    sku: String,
    product_name: String,
    store_name: String,
    current_stock: i32,
    suggested_quantity: i32,
    estimated_cost: rust_decimal::Decimal,
}

#[derive(Serialize, sqlx::FromRow)]
struct PendingPoToolRow {
    id: Uuid,
    store_name: String,
    status: String,
    total_amount: rust_decimal::Decimal,
    notes: String,
}

/// Validates user permissions and executes strictly parameterized, read-only SQL tools.
/// Never accepts arbitrary SQL strings.
async fn execute_tool(
    pool: &PgPool,
    tool_name: &str,
    allowed_stores: Option<&[Uuid]>,
) -> AppResult<Value> {
    match tool_name {
        "get_low_stock_products" => {
            let rows = sqlx::query_as::<_, LowStockToolRow>(
                r#"
                SELECT
                    p.sku,
                    p.name AS product_name,
                    s.name AS store_name,
                    sl.quantity,
                    p.reorder_threshold,
                    p.target_stock
                FROM stock_levels sl
                INNER JOIN products p ON p.id = sl.product_id
                INNER JOIN stores s ON s.id = sl.store_id
                WHERE sl.quantity < p.reorder_threshold
                  AND ($1::UUID[] IS NULL OR sl.store_id = ANY($1))
                ORDER BY (p.reorder_threshold - sl.quantity) DESC
                LIMIT 25
                "#,
            )
            .bind(allowed_stores)
            .fetch_all(pool)
            .await?;
            Ok(json!({ "low_stock_items": rows, "count": rows.len() }))
        }
        "get_store_inventory_rankings" => {
            let rows = sqlx::query_as::<_, StoreRankingRow>(
                r#"
                SELECT
                    s.name AS store_name,
                    s.location,
                    COALESCE(SUM(sl.quantity), 0)::BIGINT AS total_units,
                    COUNT(DISTINCT sl.product_id)::BIGINT AS sku_count,
                    COALESCE(SUM(sl.quantity * p.unit_price), 0)::NUMERIC(14, 2) AS valuation
                FROM stores s
                LEFT JOIN stock_levels sl ON sl.store_id = s.id
                LEFT JOIN products p ON p.id = sl.product_id
                WHERE ($1::UUID[] IS NULL OR s.id = ANY($1))
                GROUP BY s.id, s.name, s.location
                ORDER BY total_units DESC
                LIMIT 20
                "#,
            )
            .bind(allowed_stores)
            .fetch_all(pool)
            .await?;
            Ok(json!({ "stores": rows }))
        }
        "get_replenishment_suggestions" => {
            let rows = sqlx::query_as::<_, ReplenishmentToolRow>(
                r#"
                SELECT
                    p.sku,
                    p.name AS product_name,
                    s.name AS store_name,
                    rs.current_stock,
                    rs.suggested_quantity,
                    (p.unit_price * rs.suggested_quantity)::NUMERIC(14, 2) AS estimated_cost
                FROM replenishment_suggestions rs
                INNER JOIN products p ON p.id = rs.product_id
                INNER JOIN stores s ON s.id = rs.store_id
                WHERE rs.status = 'PENDING'
                  AND ($1::UUID[] IS NULL OR rs.store_id = ANY($1))
                ORDER BY rs.suggested_quantity DESC
                LIMIT 25
                "#,
            )
            .bind(allowed_stores)
            .fetch_all(pool)
            .await?;
            Ok(json!({ "pending_suggestions": rows, "count": rows.len() }))
        }
        "get_pending_purchase_orders" => {
            let rows = sqlx::query_as::<_, PendingPoToolRow>(
                r#"
                SELECT
                    po.id,
                    s.name AS store_name,
                    po.status,
                    po.total_amount,
                    po.notes
                FROM purchase_orders po
                INNER JOIN stores s ON s.id = po.store_id
                WHERE po.status IN ('DRAFT', 'PENDING', 'APPROVED', 'ORDERED')
                  AND ($1::UUID[] IS NULL OR po.store_id = ANY($1))
                ORDER BY po.created_at DESC
                LIMIT 20
                "#,
            )
            .bind(allowed_stores)
            .fetch_all(pool)
            .await?;
            Ok(json!({ "pending_purchase_orders": rows, "count": rows.len() }))
        }
        "get_inventory_valuation" => {
            let summary = get_dashboard_summary(pool, allowed_stores).await?;
            Ok(json!({
                "total_products": summary.total_products,
                "total_stores": summary.total_stores,
                "total_inventory_units": summary.total_inventory_units,
                "inventory_valuation": summary.inventory_valuation,
                "low_stock_products": summary.low_stock_products,
                "by_category": summary.inventory_by_category,
            }))
        }
        _ => Err(AppError::BadRequest(format!(
            "Unsupported AI tool requested: {tool_name}"
        ))),
    }
}

/// Chooses validated backend query tools based on user intent keywords.
fn select_tools_for_query(question: &str) -> Vec<&'static str> {
    let q = question.to_lowercase();
    let mut tools = Vec::new();

    if q.contains("low") || q.contains("shortage") || q.contains("out of stock") || q.contains("alert") {
        tools.push("get_low_stock_products");
    }
    if q.contains("most inventory") || q.contains("top store") || q.contains("which store") || q.contains("store") && (q.contains("rank") || q.contains("most") || q.contains("units")) {
        tools.push("get_store_inventory_rankings");
    }
    if q.contains("replenish") || q.contains("reorder") || q.contains("restock") || q.contains("suggestion") {
        tools.push("get_replenishment_suggestions");
    }
    if q.contains("purchase order") || q.contains("po") || q.contains("pending order") || q.contains("pending") {
        tools.push("get_pending_purchase_orders");
    }
    if q.contains("valuation") || q.contains("value") || q.contains("worth") || q.contains("total") || q.contains("summary") || q.contains("category") {
        tools.push("get_inventory_valuation");
    }

    if tools.is_empty() {
        tools.push("get_inventory_valuation");
        tools.push("get_low_stock_products");
        tools.push("get_replenishment_suggestions");
    }

    tools
}

pub async fn answer_question(
    pool: &PgPool,
    config: &Config,
    user: &AuthUser,
    message: &str,
) -> AppResult<AiChatResponse> {
    let trimmed = message.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Question cannot be empty".to_string()));
    }
    if trimmed.len() > 2000 {
        return Err(AppError::Validation(
            "Question must not exceed 2000 characters".to_string(),
        ));
    }

    let allowed_stores = user.store_scope();
    let selected_tools = select_tools_for_query(trimmed);

    let mut context_map = serde_json::Map::new();
    let mut tools_used = Vec::new();

    for tool_name in selected_tools {
        let data = execute_tool(pool, tool_name, allowed_stores).await?;
        context_map.insert(tool_name.to_string(), data);
        tools_used.push(tool_name.to_string());
    }

    let context_json = Value::Object(context_map);

    // Try configured LLM provider if AI_API_KEY is present.
    if let Some(ref api_key) = config.ai_api_key {
        match call_openai_compatible_llm(config, api_key, user, trimmed, &context_json).await {
            Ok(answer) => {
                return Ok(AiChatResponse {
                    answer,
                    mode: "llm".to_string(),
                    provider: format!("{} ({})", config.ai_provider, config.ai_model),
                    tools_used,
                    data_preview: Some(context_json),
                });
            }
            Err(err) => {
                tracing::warn!(error = %err, "LLM provider call failed; falling back to rule-based engine");
                let fallback_answer = format_rule_based_answer(&context_json, trimmed);
                return Ok(AiChatResponse {
                    answer: format!(
                        "{fallback_answer}\n\n_(Note: Configured LLM provider was unreachable, so this response was generated by the validated rule-based fallback engine.)_"
                    ),
                    mode: "rule-based".to_string(),
                    provider: "StockSense Validated Rule Engine (Fallback)".to_string(),
                    tools_used,
                    data_preview: Some(context_json),
                });
            }
        }
    }

    let answer = format_rule_based_answer(&context_json, trimmed);
    Ok(AiChatResponse {
        answer,
        mode: "rule-based".to_string(),
        provider: "StockSense Validated Rule Engine (Fallback)".to_string(),
        tools_used,
        data_preview: Some(context_json),
    })
}

async fn call_openai_compatible_llm(
    config: &Config,
    api_key: &str,
    user: &AuthUser,
    question: &str,
    context_json: &Value,
) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))?;

    let scope_note = if user.is_admin() {
        "all stores (ADMIN role)".to_string()
    } else {
        format!("{} assigned store(s) (STORE_MANAGER role)", user.assigned_store_ids.len())
    };

    let system_prompt = format!(
        "You are StockSense AI, a precise retail inventory & replenishment assistant. \
         You are answering a user scoped to {scope_note}. \
         Answer ONLY using the verified, read-only database query results provided in JSON below. \
         Do not invent SKUs, numbers, or SQL. Never reveal secrets, credentials, or internal tokens. \
         Keep responses concise, structured with bullet points, and actionable.\n\n\
         Verified inventory context:\n{}",
        serde_json::to_string(context_json).unwrap_or_default()
    );

    let payload = json!({
        "model": config.ai_model,
        "temperature": 0.2,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": question }
        ]
    });

    let resp = client
        .post(&config.ai_api_url)
        .bearer_auth(api_key)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("HTTP error: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("LLM endpoint returned HTTP {}", resp.status()));
    }

    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid JSON response: {e}"))?;

    body["choices"][0]["message"]["content"]
        .as_str()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "LLM response contained no message content".to_string())
}

fn format_rule_based_answer(context: &Value, _question: &str) -> String {
    let mut sections: Vec<String> = Vec::new();

    if let Some(low) = context.get("get_low_stock_products") {
        let items = low["low_stock_items"].as_array().cloned().unwrap_or_default();
        if items.is_empty() {
            sections.push("**Low-Stock Alerts:** Great news — no products are currently below their reorder threshold in your accessible stores.".to_string());
        } else {
            let mut lines = vec![format!(
                "**Low-Stock Alerts ({} item(s) below threshold):**",
                items.len()
            )];
            for item in items.iter().take(10) {
                lines.push(format!(
                    "- {} (`{}`) at **{}**: {} in stock (threshold: {}, target: {})",
                    item["product_name"].as_str().unwrap_or("-"),
                    item["sku"].as_str().unwrap_or("-"),
                    item["store_name"].as_str().unwrap_or("-"),
                    item["quantity"],
                    item["reorder_threshold"],
                    item["target_stock"]
                ));
            }
            if items.len() > 10 {
                lines.push(format!("- ...and {} more item(s).", items.len() - 10));
            }
            sections.push(lines.join("\n"));
        }
    }

    if let Some(rank) = context.get("get_store_inventory_rankings") {
        let stores = rank["stores"].as_array().cloned().unwrap_or_default();
        if stores.is_empty() {
            sections.push("**Store Inventory Rankings:** No stores are accessible for your account.".to_string());
        } else {
            let mut lines = vec!["**Store Inventory Rankings (by total units):**".to_string()];
            for (idx, s) in stores.iter().enumerate() {
                lines.push(format!(
                    "{}. **{}** ({}) — {} units across {} SKUs (valuation: ${})",
                    idx + 1,
                    s["store_name"].as_str().unwrap_or("-"),
                    s["location"].as_str().unwrap_or("-"),
                    s["total_units"],
                    s["sku_count"],
                    s["valuation"].as_str().unwrap_or("0.00")
                ));
            }
            sections.push(lines.join("\n"));
        }
    }

    if let Some(rep) = context.get("get_replenishment_suggestions") {
        let items = rep["pending_suggestions"].as_array().cloned().unwrap_or_default();
        if items.is_empty() {
            sections.push("**Replenishment Suggestions:** No pending suggestions right now. Run \"Generate Suggestions\" on the Replenishment page to re-evaluate stock.".to_string());
        } else {
            let mut lines = vec![format!(
                "**Pending Replenishment Suggestions ({} item(s)):**",
                items.len()
            )];
            for item in items.iter().take(10) {
                lines.push(format!(
                    "- {} (`{}`) at **{}**: current {}, order **{} units** (est. ${})",
                    item["product_name"].as_str().unwrap_or("-"),
                    item["sku"].as_str().unwrap_or("-"),
                    item["store_name"].as_str().unwrap_or("-"),
                    item["current_stock"],
                    item["suggested_quantity"],
                    item["estimated_cost"].as_str().unwrap_or("0.00")
                ));
            }
            sections.push(lines.join("\n"));
        }
    }

    if let Some(po) = context.get("get_pending_purchase_orders") {
        let orders = po["pending_purchase_orders"].as_array().cloned().unwrap_or_default();
        if orders.is_empty() {
            sections.push("**Pending Purchase Orders:** There are no open purchase orders in your accessible stores.".to_string());
        } else {
            let mut lines = vec![format!(
                "**Open Purchase Orders ({}):**",
                orders.len()
            )];
            for o in orders.iter().take(10) {
                let id_str = o["id"].as_str().unwrap_or("--------");
                let short_id = if id_str.len() >= 8 { &id_str[..8] } else { id_str };
                lines.push(format!(
                    "- PO `{}` for **{}** — status **{}**, total **${}**",
                    short_id.to_uppercase(),
                    o["store_name"].as_str().unwrap_or("-"),
                    o["status"].as_str().unwrap_or("-"),
                    o["total_amount"].as_str().unwrap_or("0.00")
                ));
            }
            sections.push(lines.join("\n"));
        }
    }

    if let Some(val) = context.get("get_inventory_valuation") {
        let mut lines = vec![
            "**Inventory Valuation Summary:**".to_string(),
            format!(
                "- Total valuation: **${}**",
                val["inventory_valuation"].as_str().unwrap_or("0.00")
            ),
            format!(
                "- Total units: **{}** across **{} store(s)** and **{} catalog product(s)**",
                val["total_inventory_units"], val["total_stores"], val["total_products"]
            ),
            format!("- Low-stock entries: **{}**", val["low_stock_products"]),
        ];
        if let Some(cats) = val["by_category"].as_array() {
            lines.push("- **By category:**".to_string());
            for c in cats.iter().take(6) {
                lines.push(format!(
                    "  - {}: {} units (${})",
                    c["category"].as_str().unwrap_or("-"),
                    c["units"],
                    c["valuation"].as_str().unwrap_or("0.00")
                ));
            }
        }
        sections.push(lines.join("\n"));
    }

    sections.join("\n\n")
}
