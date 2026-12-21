use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    errors::AppResult,
    models::replenishment::{GenerateReplenishmentResponse, ReplenishmentSuggestion},
};

/// Pure business logic for calculating replenishment quantity.
///
/// Rules:
/// - Triggers strictly when `current_stock < reorder_threshold`.
/// - Suggested quantity is `target_stock - current_stock`.
/// - Never returns zero or negative quantities.
pub fn calculate_suggested_quantity(
    current_stock: i32,
    reorder_threshold: i32,
    target_stock: i32,
) -> Option<i32> {
    if current_stock >= reorder_threshold {
        return None;
    }
    let safe_current = current_stock.max(0);
    let diff = target_stock - safe_current;
    if diff > 0 {
        Some(diff)
    } else {
        None
    }
}

#[derive(sqlx::FromRow)]
struct StockCandidate {
    product_id: Uuid,
    store_id: Uuid,
    current_stock: i32,
    reorder_threshold: i32,
    target_stock: i32,
}

/// Evaluates every product in every accessible store and creates non-duplicate
/// PENDING replenishment suggestions inside a database transaction.
pub async fn generate_suggestions(
    pool: &PgPool,
    store_filter: Option<Uuid>,
    allowed_stores: Option<&[Uuid]>,
) -> AppResult<GenerateReplenishmentResponse> {
    if let Some(allowed) = allowed_stores {
        if allowed.is_empty() {
            return Ok(GenerateReplenishmentResponse {
                generated_count: 0,
                skipped_duplicates: 0,
                evaluated_pairs: 0,
                suggestions: Vec::new(),
            });
        }
    }

    let mut tx = pool.begin().await?;

    let candidates: Vec<StockCandidate> = sqlx::query_as(
        r#"
        SELECT
            p.id AS product_id,
            s.id AS store_id,
            COALESCE(sl.quantity, 0)::INTEGER AS current_stock,
            p.reorder_threshold,
            p.target_stock
        FROM products p
        CROSS JOIN stores s
        LEFT JOIN stock_levels sl
            ON sl.product_id = p.id AND sl.store_id = s.id
        WHERE ($1::UUID IS NULL OR s.id = $1)
          AND ($2::UUID[] IS NULL OR s.id = ANY($2))
        ORDER BY s.name ASC, p.name ASC
        "#,
    )
    .bind(store_filter)
    .bind(allowed_stores)
    .fetch_all(&mut *tx)
    .await?;

    let evaluated_pairs = candidates.len();
    let mut generated_ids: Vec<Uuid> = Vec::new();
    let mut skipped_duplicates: usize = 0;

    for candidate in candidates {
        let Some(suggested_qty) = calculate_suggested_quantity(
            candidate.current_stock,
            candidate.reorder_threshold,
            candidate.target_stock,
        ) else {
            continue;
        };

        let inserted_id: Option<Uuid> = sqlx::query_scalar(
            r#"
            INSERT INTO replenishment_suggestions (
                product_id, store_id, current_stock, reorder_threshold,
                target_stock, suggested_quantity, status
            )
            VALUES ($1, $2, $3, $4, $5, $6, 'PENDING')
            ON CONFLICT (product_id, store_id) WHERE status = 'PENDING'
            DO NOTHING
            RETURNING id
            "#,
        )
        .bind(candidate.product_id)
        .bind(candidate.store_id)
        .bind(candidate.current_stock.max(0))
        .bind(candidate.reorder_threshold)
        .bind(candidate.target_stock)
        .bind(suggested_qty)
        .fetch_optional(&mut *tx)
        .await?;

        match inserted_id {
            Some(id) => generated_ids.push(id),
            None => {
                // Keep existing pending suggestion metrics fresh without duplicating rows.
                sqlx::query(
                    r#"
                    UPDATE replenishment_suggestions
                    SET current_stock = $3,
                        reorder_threshold = $4,
                        target_stock = $5,
                        suggested_quantity = $6,
                        updated_at = NOW()
                    WHERE product_id = $1 AND store_id = $2 AND status = 'PENDING'
                    "#,
                )
                .bind(candidate.product_id)
                .bind(candidate.store_id)
                .bind(candidate.current_stock.max(0))
                .bind(candidate.reorder_threshold)
                .bind(candidate.target_stock)
                .bind(suggested_qty)
                .execute(&mut *tx)
                .await?;
                skipped_duplicates += 1;
            }
        }
    }

    let suggestions = if generated_ids.is_empty() {
        Vec::new()
    } else {
        sqlx::query_as::<_, ReplenishmentSuggestion>(
            r#"
            SELECT
                rs.id,
                rs.product_id,
                p.sku,
                p.name AS product_name,
                p.category,
                p.unit_price,
                rs.store_id,
                s.name AS store_name,
                rs.current_stock,
                rs.reorder_threshold,
                rs.target_stock,
                rs.suggested_quantity,
                (p.unit_price * rs.suggested_quantity)::NUMERIC(14, 2) AS estimated_cost,
                rs.status,
                rs.purchase_order_id,
                rs.created_at,
                rs.updated_at
            FROM replenishment_suggestions rs
            INNER JOIN products p ON p.id = rs.product_id
            INNER JOIN stores s ON s.id = rs.store_id
            WHERE rs.id = ANY($1)
            ORDER BY rs.suggested_quantity DESC
            "#,
        )
        .bind(&generated_ids)
        .fetch_all(&mut *tx)
        .await?
    };

    tx.commit().await?;

    Ok(GenerateReplenishmentResponse {
        generated_count: generated_ids.len(),
        skipped_duplicates,
        evaluated_pairs,
        suggestions,
    })
}
