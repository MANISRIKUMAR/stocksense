use axum::{extract::State, http::StatusCode, Json};
use serde_json::json;
use uuid::Uuid;

use crate::{
    errors::{AppError, AppResult},
    middleware::auth::AuthUser,
    models::user::{
        AuthResponse, LoginRequest, RegisterRequest, UserRow, UserWithStores, ROLE_STORE_MANAGER,
    },
    services::auth_service::{
        create_jwt, hash_password, load_user_with_stores, validate_email, validate_password,
        verify_password,
    },
    AppState,
};

pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> AppResult<(StatusCode, Json<AuthResponse>)> {
    let name = req.name.trim().to_string();
    if name.is_empty() || name.len() > 120 {
        return Err(AppError::Validation(
            "Name is required and must be at most 120 characters".to_string(),
        ));
    }

    let email = validate_email(&req.email)?;
    validate_password(&req.password)?;

    let password_hash = hash_password(&req.password)?;

    // Self-registration always assigns STORE_MANAGER to prevent privilege escalation.
    let role = ROLE_STORE_MANAGER;

    let user_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO users (name, email, password_hash, role)
        VALUES ($1, $2, $3, $4)
        RETURNING id
        "#,
    )
    .bind(&name)
    .bind(&email)
    .bind(&password_hash)
    .bind(role)
    .fetch_one(&state.pool)
    .await
    .map_err(|e| AppError::from_db_err(e, "User registration"))?;

    let token = create_jwt(
        user_id,
        &email,
        role,
        &state.config.jwt_secret,
        state.config.jwt_expires_in_hours,
    )?;

    let user = load_user_with_stores(&state.pool, user_id).await?;
    Ok((StatusCode::CREATED, Json(AuthResponse { token, user })))
}

pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> AppResult<Json<AuthResponse>> {
    let email = validate_email(&req.email)?;
    if req.password.is_empty() {
        return Err(AppError::Validation("Password is required".to_string()));
    }

    let user_row = sqlx::query_as::<_, UserRow>(
        "SELECT id, name, email, password_hash, role, created_at FROM users WHERE email = $1",
    )
    .bind(&email)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::Unauthorized("Invalid email or password".to_string()))?;

    let valid = verify_password(&req.password, &user_row.password_hash)?;
    if !valid {
        return Err(AppError::Unauthorized("Invalid email or password".to_string()));
    }

    let token = create_jwt(
        user_row.id,
        &user_row.email,
        &user_row.role,
        &state.config.jwt_secret,
        state.config.jwt_expires_in_hours,
    )?;

    let user = load_user_with_stores(&state.pool, user_row.id).await?;
    Ok(Json(AuthResponse { token, user }))
}

pub async fn logout(_user: AuthUser) -> Json<serde_json::Value> {
    Json(json!({ "message": "Signed out successfully" }))
}

pub async fn me(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<UserWithStores>> {
    let profile = load_user_with_stores(&state.pool, user.id).await?;
    Ok(Json(profile))
}
