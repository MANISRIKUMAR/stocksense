use axum::{extract::State, Json};

use crate::{
    errors::AppResult,
    middleware::auth::AuthUser,
    models::ai::{AiChatRequest, AiChatResponse, AiStatusResponse},
    services::ai_service::{answer_question, get_ai_status},
    AppState,
};

pub async fn status(
    State(state): State<AppState>,
    _user: AuthUser,
) -> Json<AiStatusResponse> {
    Json(get_ai_status(&state.config))
}

pub async fn chat(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<AiChatRequest>,
) -> AppResult<Json<AiChatResponse>> {
    let response = answer_question(&state.pool, &state.config, &user, &req.message).await?;
    Ok(Json(response))
}
