use axum::{
    http::{header, HeaderValue, Method},
    routing::{delete, get, post, put},
    Router,
};
use tower_http::{cors::CorsLayer, trace::TraceLayer};

use crate::{handlers, AppState};

pub fn build_router(state: AppState) -> Router {
    let allowed_origins: Vec<HeaderValue> = state
        .config
        .cors_origins
        .iter()
        .filter_map(|origin| origin.parse::<HeaderValue>().ok())
        .collect();

    let cors = CorsLayer::new()
        .allow_origin(allowed_origins)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE, header::ACCEPT]);

    let api_routes = Router::new()
        // Health
        .route("/health", get(handlers::health::health_check))
        // Authentication
        .route("/auth/register", post(handlers::auth::register))
        .route("/auth/login", post(handlers::auth::login))
        .route("/auth/logout", post(handlers::auth::logout))
        .route("/auth/me", get(handlers::auth::me))
        // Users (ADMIN only)
        .route(
            "/users",
            get(handlers::users::list_users).post(handlers::users::create_user),
        )
        .route("/users/:id/role", put(handlers::users::update_user_role))
        .route(
            "/users/:id/stores",
            put(handlers::users::assign_user_stores),
        )
        .route("/users/:id", delete(handlers::users::delete_user))
        // Products
        .route(
            "/products",
            get(handlers::products::list_products).post(handlers::products::create_product),
        )
        .route(
            "/products/:id",
            get(handlers::products::get_product)
                .put(handlers::products::update_product)
                .delete(handlers::products::delete_product),
        )
        // Stores
        .route(
            "/stores",
            get(handlers::stores::list_stores).post(handlers::stores::create_store),
        )
        .route(
            "/stores/:id",
            get(handlers::stores::get_store)
                .put(handlers::stores::update_store)
                .delete(handlers::stores::delete_store),
        )
        // Inventory
        .route("/inventory", get(handlers::inventory::list_inventory))
        .route(
            "/inventory/store/:store_id",
            get(handlers::inventory::get_store_inventory),
        )
        .route(
            "/inventory/adjust",
            post(handlers::inventory::adjust_inventory),
        )
        .route(
            "/inventory/low-stock",
            get(handlers::inventory::list_low_stock),
        )
        .route(
            "/inventory/movements",
            get(handlers::inventory::list_movements),
        )
        .route("/inventory/:id", put(handlers::inventory::update_inventory))
        // Purchase Orders
        .route(
            "/purchase-orders",
            get(handlers::purchase_orders::list_purchase_orders)
                .post(handlers::purchase_orders::create_purchase_order),
        )
        .route(
            "/purchase-orders/:id",
            get(handlers::purchase_orders::get_purchase_order),
        )
        .route(
            "/purchase-orders/:id/status",
            put(handlers::purchase_orders::update_purchase_order_status),
        )
        // Replenishment
        .route(
            "/replenishment/suggestions",
            get(handlers::replenishment::list_suggestions),
        )
        .route(
            "/replenishment/generate",
            post(handlers::replenishment::generate),
        )
        .route(
            "/replenishment/suggestions/:id/dismiss",
            put(handlers::replenishment::dismiss_suggestion),
        )
        .route(
            "/replenishment/suggestions/:id/convert-to-po",
            post(handlers::replenishment::convert_suggestion_to_po),
        )
        // Dashboard
        .route("/dashboard/summary", get(handlers::dashboard::summary))
        // AI Assistant
        .route("/ai/status", get(handlers::ai::status))
        .route("/ai/chat", post(handlers::ai::chat));

    Router::new()
        .nest("/api", api_routes)
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}
