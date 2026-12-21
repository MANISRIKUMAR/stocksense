use async_trait::async_trait;
use axum::{
    extract::FromRequestParts,
    http::{header::AUTHORIZATION, request::Parts},
};
use sqlx::Row;
use uuid::Uuid;

use crate::{
    errors::AppError,
    models::user::ROLE_ADMIN,
    services::auth_service::verify_jwt,
    AppState,
};

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub role: String,
    pub assigned_store_ids: Vec<Uuid>,
}

impl AuthUser {
    pub fn is_admin(&self) -> bool {
        self.role == ROLE_ADMIN
    }

    pub fn require_admin(&self) -> Result<(), AppError> {
        if self.is_admin() {
            Ok(())
        } else {
            Err(AppError::Forbidden(
                "Administrator privileges are required for this action".to_string(),
            ))
        }
    }

    pub fn can_access_store(&self, store_id: Uuid) -> bool {
        self.is_admin() || self.assigned_store_ids.contains(&store_id)
    }

    pub fn ensure_store_access(&self, store_id: Uuid) -> Result<(), AppError> {
        if self.can_access_store(store_id) {
            Ok(())
        } else {
            Err(AppError::Forbidden(
                "You do not have access to this store".to_string(),
            ))
        }
    }

    /// Returns `None` for admins (unrestricted), or `Some(store_ids)` for store managers.
    pub fn store_scope(&self) -> Option<&[Uuid]> {
        if self.is_admin() {
            None
        } else {
            Some(&self.assigned_store_ids)
        }
    }
}

#[async_trait]
impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or_else(|| AppError::Unauthorized("Missing Authorization header".to_string()))?;

        let token = auth_header
            .strip_prefix("Bearer ")
            .or_else(|| auth_header.strip_prefix("bearer "))
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .ok_or_else(|| {
                AppError::Unauthorized("Invalid Authorization header format".to_string())
            })?;

        let claims = verify_jwt(token, &state.config.jwt_secret)?;
        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| AppError::Unauthorized("Invalid token subject".to_string()))?;

        let user_row = sqlx::query("SELECT id, name, email, role FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&state.pool)
            .await?
            .ok_or_else(|| AppError::Unauthorized("User account no longer exists".to_string()))?;

        let role: String = user_row.get("role");
        let assigned_store_ids = if role == ROLE_ADMIN {
            Vec::new()
        } else {
            sqlx::query_scalar::<_, Uuid>(
                "SELECT store_id FROM store_assignments WHERE user_id = $1 ORDER BY store_id",
            )
            .bind(user_id)
            .fetch_all(&state.pool)
            .await?
        };

        Ok(AuthUser {
            id: user_row.get("id"),
            name: user_row.get("name"),
            email: user_row.get("email"),
            role,
            assigned_store_ids,
        })
    }
}
