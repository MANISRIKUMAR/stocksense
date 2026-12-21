use axum::{extract::State, Json};

use crate::{
    errors::AppResult,
    middleware::auth::AuthUser,
    models::dashboard::DashboardSummary,
    services::dashboard_service::get_dashboard_summary,
    AppState,
};

pub async fn summary(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<DashboardSummary>> {
    let data = get_dashboard_summary(&state.pool, user.store_scope()).await?;
    Ok(Json(data))
}
