use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    errors::{AppError, AppResult},
    models::user::{UserPublic, UserWithStores, ROLE_ADMIN, ROLE_STORE_MANAGER},
};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub: String,
    pub email: String,
    pub role: String,
    pub iat: i64,
    pub exp: i64,
}

pub fn hash_password(password: &str) -> AppResult<String> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(format!("Password hashing failed: {e}")))
}

pub fn verify_password(password: &str, password_hash: &str) -> AppResult<bool> {
    let parsed_hash = PasswordHash::new(password_hash)
        .map_err(|e| AppError::Internal(format!("Invalid stored password hash: {e}")))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .is_ok())
}

pub fn create_jwt(
    user_id: Uuid,
    email: &str,
    role: &str,
    secret: &str,
    expires_in_hours: i64,
) -> AppResult<String> {
    let now = Utc::now();
    let exp = now + Duration::hours(expires_in_hours);

    let claims = Claims {
        sub: user_id.to_string(),
        email: email.to_string(),
        role: role.to_string(),
        iat: now.timestamp(),
        exp: exp.timestamp(),
    };

    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(format!("Failed to sign JWT: {e}")))
}

pub fn verify_jwt(token: &str, secret: &str) -> AppResult<Claims> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.validate_exp = true;
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )
    .map(|data| data.claims)
    .map_err(|e| AppError::Unauthorized(format!("Invalid or expired token: {e}")))
}

pub fn validate_email(email: &str) -> AppResult<String> {
    let trimmed = email.trim().to_lowercase();
    if trimmed.is_empty() || !trimmed.contains('@') || !trimmed.contains('.') || trimmed.len() > 255 {
        return Err(AppError::Validation("Please provide a valid email address".to_string()));
    }
    Ok(trimmed)
}

pub fn validate_password(password: &str) -> AppResult<()> {
    if password.len() < 8 {
        return Err(AppError::Validation(
            "Password must be at least 8 characters long".to_string(),
        ));
    }
    if password.len() > 128 {
        return Err(AppError::Validation(
            "Password must not exceed 128 characters".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_role(role: &str) -> AppResult<String> {
    let normalized = role.trim().to_uppercase();
    if normalized == ROLE_ADMIN || normalized == ROLE_STORE_MANAGER {
        Ok(normalized)
    } else {
        Err(AppError::Validation(
            "Role must be either ADMIN or STORE_MANAGER".to_string(),
        ))
    }
}

pub async fn load_user_with_stores(pool: &PgPool, user_id: Uuid) -> AppResult<UserWithStores> {
    let user = sqlx::query_as::<_, UserPublic>(
        "SELECT id, name, email, role, created_at FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;

    let stores: Vec<(Uuid, String)> = sqlx::query_as(
        r#"
        SELECT s.id, s.name
        FROM store_assignments sa
        INNER JOIN stores s ON s.id = sa.store_id
        WHERE sa.user_id = $1
        ORDER BY s.name ASC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    let (assigned_store_ids, assigned_store_names): (Vec<Uuid>, Vec<String>) =
        stores.into_iter().unzip();

    Ok(UserWithStores {
        id: user.id,
        name: user.name,
        email: user.email,
        role: user.role,
        assigned_store_ids,
        assigned_store_names,
        created_at: user.created_at,
    })
}
