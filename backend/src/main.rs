use std::net::SocketAddr;
use tokio::net::TcpListener;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use stocksense_backend::{
    config::Config,
    database::{create_pool, run_migrations},
    routes::build_router,
    services::seed_service::seed_if_empty,
    AppState,
};

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| {
            "info,stocksense_backend=debug,tower_http=info".into()
        }))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Config::from_env().unwrap_or_else(|err| {
        tracing::error!(error = %err, "Configuration error");
        std::process::exit(1);
    });

    tracing::info!("Connecting to PostgreSQL...");
    let pool = create_pool(&config.database_url).await.unwrap_or_else(|err| {
        tracing::error!(error = %err, "Failed to connect to PostgreSQL");
        std::process::exit(1);
    });

    tracing::info!("Running database migrations...");
    run_migrations(&pool).await.unwrap_or_else(|err| {
        tracing::error!(error = %err, "Failed to run database migrations");
        std::process::exit(1);
    });

    if let Err(err) = seed_if_empty(&pool, &config).await {
        tracing::warn!(error = %err, "Initial data seeding encountered an error");
    }

    let addr: SocketAddr = format!("{}:{}", config.server_host, config.server_port)
        .parse()
        .unwrap_or_else(|err| {
            tracing::error!(error = %err, "Invalid bind address");
            std::process::exit(1);
        });

    let ai_mode = if config.ai_enabled() {
        format!("LLM ({})", config.ai_model)
    } else {
        "Rule-based fallback (AI_API_KEY not set)".to_string()
    };
    tracing::info!(%addr, ai_mode = %ai_mode, "StockSense API server listening");

    let state = AppState::new(pool, config);
    let app = build_router(state);

    let listener = TcpListener::bind(addr).await.unwrap_or_else(|err| {
        tracing::error!(error = %err, "Failed to bind TCP listener");
        std::process::exit(1);
    });

    axum::serve(listener, app).await.unwrap_or_else(|err| {
        tracing::error!(error = %err, "Server error");
        std::process::exit(1);
    });
}
