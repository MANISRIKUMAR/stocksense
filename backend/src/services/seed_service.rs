use rust_decimal::Decimal;
use sqlx::PgPool;
use std::str::FromStr;
use uuid::Uuid;

use crate::{
    config::Config,
    errors::AppResult,
    models::user::{ROLE_ADMIN, ROLE_STORE_MANAGER},
    services::{auth_service::hash_password, replenishment_service::generate_suggestions},
};

/// Seeds initial PostgreSQL records when `SEED_DEMO_DATA=true` and no users exist yet.
/// Idempotent: safely does nothing on subsequent startups.
pub async fn seed_if_empty(pool: &PgPool, config: &Config) -> AppResult<()> {
    if !config.seed_demo_data {
        return Ok(());
    }

    let existing_users: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(pool)
        .await?;

    if existing_users > 0 {
        tracing::info!("Database already contains data; skipping seed");
        return Ok(());
    }

    tracing::info!("Seeding initial StockSense data into PostgreSQL...");

    let admin_hash = hash_password(&config.seed_admin_password)?;
    let manager_hash = hash_password(&config.seed_manager_password)?;

    let admin_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO users (name, email, password_hash, role)
        VALUES ($1, $2, $3, $4)
        RETURNING id
        "#,
    )
    .bind("Alex Morgan")
    .bind(config.seed_admin_email.to_lowercase())
    .bind(admin_hash)
    .bind(ROLE_ADMIN)
    .fetch_one(pool)
    .await?;

    let manager_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO users (name, email, password_hash, role)
        VALUES ($1, $2, $3, $4)
        RETURNING id
        "#,
    )
    .bind("Jordan Rivera")
    .bind(config.seed_manager_email.to_lowercase())
    .bind(manager_hash)
    .bind(ROLE_STORE_MANAGER)
    .fetch_one(pool)
    .await?;

    // Stores
    let stores_data = [
        ("Downtown Flagship", "120 Market St, San Francisco, CA"),
        ("Westside Retail Hub", "845 Ocean Ave, Santa Monica, CA"),
        ("Austin Eastside", "2100 E Cesar Chavez St, Austin, TX"),
    ];

    let mut store_ids = Vec::new();
    for (name, location) in stores_data {
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO stores (name, location) VALUES ($1, $2) RETURNING id",
        )
        .bind(name)
        .bind(location)
        .fetch_one(pool)
        .await?;
        store_ids.push(id);
    }

    // Assign STORE_MANAGER to first two stores
    for sid in store_ids.iter().take(2) {
        sqlx::query(
            "INSERT INTO store_assignments (user_id, store_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(manager_id)
        .bind(sid)
        .execute(pool)
        .await?;
    }

    // Products
    let products_data = [
        ("SKU-ELC-101", "Wireless Barcode Scanner", "Handheld 2D Bluetooth inventory scanner", "Electronics", "89.99", 15, 40),
        ("SKU-ELC-102", "Thermal Receipt Printer", "80mm USB/LAN high-speed POS printer", "Electronics", "149.50", 10, 25),
        ("SKU-ELC-103", "Smart Shelf Label (10-pack)", "E-ink wireless electronic price tags", "Electronics", "119.00", 12, 30),
        ("SKU-APP-201", "Canvas Work Apron", "Heavy-duty cotton retail staff apron", "Apparel", "24.50", 20, 60),
        ("SKU-APP-202", "Safety Vest Hi-Vis", "Stockroom ANSI Class 2 visibility vest", "Apparel", "16.00", 25, 70),
        ("SKU-PKG-301", "Kraft Shipping Box (M)", "Recycled corrugated mailer 12x9x6", "Packaging", "1.45", 100, 350),
        ("SKU-PKG-302", "Thermal Shipping Labels", "4x6 fanfold label stack (1000 labels)", "Packaging", "19.99", 30, 90),
        ("SKU-PKG-303", "Tamper-Evident Packing Tape", "48mm x 100m acrylic carton tape", "Packaging", "4.25", 40, 120),
        ("SKU-BEV-401", "Cold Brew Concentrate 1L", "Artisan retail cafe concentrate bottle", "Beverages", "11.50", 25, 75),
        ("SKU-BEV-402", "Sparkling Mineral Water Case", "24 x 355ml aluminum cans", "Beverages", "18.00", 20, 60),
        ("SKU-HOM-501", "Cedar Counter Display Tray", "Modular wood merchandising organizer", "Home & Store", "34.00", 10, 28),
        ("SKU-HOM-502", "Anti-Fatigue Floor Mat", "Ergonomic checkout stand comfort mat", "Home & Store", "48.00", 8, 22),
    ];

    let mut product_ids = Vec::new();
    let mut product_prices = Vec::new();
    for (sku, name, desc, cat, price, threshold, target) in products_data {
        let unit_price = Decimal::from_str(price).unwrap_or(Decimal::ZERO);
        let id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO products (sku, name, description, category, unit_price, reorder_threshold, target_stock)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING id
            "#,
        )
        .bind(sku)
        .bind(name)
        .bind(desc)
        .bind(cat)
        .bind(unit_price)
        .bind(threshold)
        .bind(target)
        .fetch_one(pool)
        .await?;
        product_ids.push(id);
        product_prices.push(unit_price);
    }

    // Deterministic initial stock quantities (deliberately includes several low-stock cases)
    let quantities: [[i32; 12]; 3] = [
        [8, 14, 7, 35, 18, 65, 42, 80, 19, 32, 12, 5],   // Downtown Flagship
        [22, 6, 15, 14, 40, 180, 16, 25, 45, 11, 14, 10], // Westside Retail Hub
        [18, 16, 9, 52, 29, 210, 58, 95, 28, 24, 6, 14],  // Austin Eastside
    ];

    for (s_idx, store_id) in store_ids.iter().enumerate() {
        for (p_idx, product_id) in product_ids.iter().enumerate() {
            let qty = quantities[s_idx][p_idx];
            sqlx::query(
                r#"
                INSERT INTO stock_levels (product_id, store_id, quantity)
                VALUES ($1, $2, $3)
                "#,
            )
            .bind(product_id)
            .bind(store_id)
            .bind(qty)
            .execute(pool)
            .await?;

            sqlx::query(
                r#"
                INSERT INTO stock_movements (product_id, store_id, movement_type, quantity, reference, created_by, created_at)
                VALUES ($1, $2, 'IN', $3, 'INITIAL-LOAD', $4, NOW() - INTERVAL '6 days')
                "#,
            )
            .bind(product_id)
            .bind(store_id)
            .bind(qty + ((p_idx as i32 + s_idx as i32) % 9))
            .bind(admin_id)
            .execute(pool)
            .await?;

            let out_qty = ((p_idx as i32 + s_idx as i32) % 9).max(1);
            sqlx::query(
                r#"
                INSERT INTO stock_movements (product_id, store_id, movement_type, quantity, reference, created_by, created_at)
                VALUES ($1, $2, 'OUT', $3, 'POS-DAILY-SYNC', $4, NOW() - (($5::INT) * INTERVAL '1 day'))
                "#,
            )
            .bind(product_id)
            .bind(store_id)
            .bind(out_qty)
            .bind(manager_id)
            .bind((p_idx % 5) as i32 + 1)
            .execute(pool)
            .await?;
        }
    }

    // Seed 2 purchase orders
    let po1_total = product_prices[0] * Decimal::from(25) + product_prices[5] * Decimal::from(200);
    let po1_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO purchase_orders (store_id, status, total_amount, created_by, notes, created_at)
        VALUES ($1, 'PENDING', $2, $3, 'Weekly restock for scanners and shipping boxes', NOW() - INTERVAL '2 days')
        RETURNING id
        "#,
    )
    .bind(store_ids[0])
    .bind(po1_total)
    .bind(manager_id)
    .fetch_one(pool)
    .await?;

    sqlx::query(
        "INSERT INTO purchase_order_items (purchase_order_id, product_id, quantity, unit_price) VALUES ($1, $2, $3, $4), ($1, $5, $6, $7)",
    )
    .bind(po1_id)
    .bind(product_ids[0])
    .bind(25)
    .bind(product_prices[0])
    .bind(product_ids[5])
    .bind(200)
    .bind(product_prices[5])
    .execute(pool)
    .await?;

    let po2_total = product_prices[1] * Decimal::from(15) + product_prices[6] * Decimal::from(50);
    let po2_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO purchase_orders (store_id, status, total_amount, created_by, notes, created_at)
        VALUES ($1, 'APPROVED', $2, $3, 'Q4 thermal printer & label restock', NOW() - INTERVAL '5 days')
        RETURNING id
        "#,
    )
    .bind(store_ids[1])
    .bind(po2_total)
    .bind(admin_id)
    .fetch_one(pool)
    .await?;

    sqlx::query(
        "INSERT INTO purchase_order_items (purchase_order_id, product_id, quantity, unit_price) VALUES ($1, $2, $3, $4), ($1, $5, $6, $7)",
    )
    .bind(po2_id)
    .bind(product_ids[1])
    .bind(15)
    .bind(product_prices[1])
    .bind(product_ids[6])
    .bind(50)
    .bind(product_prices[6])
    .execute(pool)
    .await?;

    // Run real replenishment engine to populate initial suggestions
    let _ = generate_suggestions(pool, None, None).await?;

    tracing::info!("Initial seed complete");
    Ok(())
}
