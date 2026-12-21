//! PostgreSQL-backed API integration tests.
//!
//! Run against a live PostgreSQL test database:
//!   DATABASE_URL=postgres://stocksense:password@localhost:5432/stocksense_test \
//!   cargo test --test api_integration_tests -- --ignored --test-threads=1

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use stocksense_backend::{
    config::Config,
    database::{create_pool, run_migrations},
    routes::build_router,
    services::{auth_service::hash_password, replenishment_service::generate_suggestions},
    AppState,
};
use tower::ServiceExt;
use uuid::Uuid;

fn test_config(database_url: String) -> Config {
    Config {
        database_url,
        server_host: "127.0.0.1".to_string(),
        server_port: 0,
        jwt_secret: "integration_test_secret_key_with_32_plus_characters".to_string(),
        jwt_expires_in_hours: 1,
        cors_origins: vec!["http://localhost:5173".to_string()],
        seed_demo_data: false,
        seed_admin_email: "admin@test.io".to_string(),
        seed_admin_password: "AdminPassword123!".to_string(),
        seed_manager_email: "mgr@test.io".to_string(),
        seed_manager_password: "ManagerPassword123!".to_string(),
        ai_provider: "openai-compatible".to_string(),
        ai_api_url: "https://api.openai.com/v1/chat/completions".to_string(),
        ai_api_key: None,
        ai_model: "gpt-4o-mini".to_string(),
    }
}

async fn response_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

#[tokio::test]
#[ignore = "Requires live PostgreSQL instance via DATABASE_URL"]
async fn full_auth_rbac_inventory_po_and_replenishment_flow() {
    let db_url = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set for integration tests");
    let pool = create_pool(&db_url).await.expect("connect to postgres");
    run_migrations(&pool).await.expect("run migrations");

    let cfg = test_config(db_url);
    let state = AppState::new(pool.clone(), cfg);
    let app = build_router(state);

    // 1. Unauthenticated request must return 401
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/products")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // 2. Register a STORE_MANAGER
    let unique_suffix = &Uuid::new_v4().to_string()[..8];
    let mgr_email = format!("mgr-{unique_suffix}@test.io");
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "name": "Test Manager",
                        "email": mgr_email,
                        "password": "StrongPassword123!"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let mgr_body = response_json(res).await;
    let mgr_token = mgr_body["token"].as_str().unwrap().to_string();
    assert_eq!(mgr_body["user"]["role"], "STORE_MANAGER");

    // 3. STORE_MANAGER cannot create products (403 Forbidden)
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/products")
                .header(header::AUTHORIZATION, format!("Bearer {mgr_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "sku": format!("FORB-{unique_suffix}"),
                        "name": "Forbidden Item",
                        "category": "Test",
                        "unit_price": 10.0,
                        "reorder_threshold": 5,
                        "target_stock": 20
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // 4. Create ADMIN directly in DB and log in
    let admin_email = format!("admin-{unique_suffix}@test.io");
    let admin_hash = hash_password("AdminPass123!").unwrap();
    sqlx::query("INSERT INTO users (name, email, password_hash, role) VALUES ('Admin', $1, $2, 'ADMIN')")
        .bind(&admin_email)
        .bind(&admin_hash)
        .execute(&pool)
        .await
        .unwrap();

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "email": admin_email, "password": "AdminPass123!" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let admin_token = response_json(res).await["token"].as_str().unwrap().to_string();

    // 5. ADMIN creates a store and product
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/stores")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "name": format!("Store {unique_suffix}"), "location": "Test City" })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let store_id: Uuid = response_json(res).await["id"].as_str().unwrap().parse().unwrap();

    let sku = format!("SKU-{unique_suffix}").to_uppercase();
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/products")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "sku": sku,
                        "name": "Integration Widget",
                        "category": "Testing",
                        "unit_price": 25.00,
                        "reorder_threshold": 20,
                        "target_stock": 50
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let product_id: Uuid = response_json(res).await["id"].as_str().unwrap().parse().unwrap();

    // 6. Duplicate SKU must fail with 409 Conflict
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/products")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "sku": sku,
                        "name": "Duplicate SKU",
                        "category": "Testing",
                        "unit_price": 25.00,
                        "reorder_threshold": 10,
                        "target_stock": 30
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CONFLICT);

    // 7. Set stock to 10 (below threshold 20), run replenishment twice -> no duplicates
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/inventory/adjust")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "product_id": product_id,
                        "store_id": store_id,
                        "movement_type": "IN",
                        "quantity": 10,
                        "reference": "INIT"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let first_run = generate_suggestions(&pool, Some(store_id), None).await.unwrap();
    assert_eq!(first_run.generated_count, 1);
    assert_eq!(first_run.suggestions[0].suggested_quantity, 40);

    let second_run = generate_suggestions(&pool, Some(store_id), None).await.unwrap();
    assert_eq!(second_run.generated_count, 0);
    assert_eq!(second_run.skipped_duplicates, 1);

    // 8. Unassigned STORE_MANAGER cannot access this store (403)
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/inventory/store/{store_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {mgr_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // 9. AI assistant rule-based fallback responds cleanly without secrets
    let res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/ai/chat")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "message": "Which products are low on stock?" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let ai_body = response_json(res).await;
    assert_eq!(ai_body["mode"], "rule-based");
    assert!(ai_body["answer"].as_str().unwrap().contains("Integration Widget"));

    // Cleanup test records
    let _ = sqlx::query("DELETE FROM stores WHERE id = $1").bind(store_id).execute(&pool).await;
    let _ = sqlx::query("DELETE FROM products WHERE id = $1").bind(product_id).execute(&pool).await;
    let _ = sqlx::query("DELETE FROM users WHERE email = ANY($1)")
        .bind(vec![admin_email, mgr_email])
        .execute(&pool)
        .await;
}
