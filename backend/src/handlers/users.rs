use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use crate::{
    errors::{AppError, AppResult},
    middleware::auth::AuthUser,
    models::user::{
        AssignStoresRequest, CreateUserRequest, UpdateUserRoleRequest, UserPublic, UserWithStores,
    },
    services::auth_service::{
        hash_password, load_user_with_stores, validate_email, validate_password, validate_role,
    },
    AppState,
};

pub async fn list_users(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<Vec<UserWithStores>>> {
    user.require_admin()?;

    let users = sqlx::query_as::<_, UserPublic>(
        "SELECT id, name, email, role, created_at FROM users ORDER BY created_at DESC",
    )
    .fetch_all(&state.pool)
    .await?;

    let mut result = Vec::with_capacity(users.len());
    for u in users {
        let stores: Vec<(Uuid, String)> = sqlx::query_as(
            r#"
            SELECT s.id, s.name
            FROM store_assignments sa
            INNER JOIN stores s ON s.id = sa.store_id
            WHERE sa.user_id = $1
            ORDER BY s.name ASC
            "#,
        )
        .bind(u.id)
        .fetch_all(&state.pool)
        .await?;
        let (assigned_store_ids, assigned_store_names) = stores.into_iter().unzip();

        result.push(UserWithStores {
            id: u.id,
            name: u.name,
            email: u.email,
            role: u.role,
            assigned_store_ids,
            assigned_store_names,
            created_at: u.created_at,
        });
    }

    Ok(Json(result))
}

pub async fn create_user(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<CreateUserRequest>,
) -> AppResult<(StatusCode, Json<UserWithStores>)> {
    user.require_admin()?;

    let name = req.name.trim().to_string();
    if name.is_empty() || name.len() > 120 {
        return Err(AppError::Validation(
            "Name is required and must be at most 120 characters".to_string(),
        ));
    }

    let email = validate_email(&req.email)?;
    validate_password(&req.password)?;
    let role = validate_role(&req.role)?;
    let password_hash = hash_password(&req.password)?;

    let mut tx = state.pool.begin().await?;

    let new_user_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO users (name, email, password_hash, role)
        VALUES ($1, $2, $3, $4)
        RETURNING id
        "#,
    )
    .bind(&name)
    .bind(&email)
    .bind(&password_hash)
    .bind(&role)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| AppError::from_db_err(e, "Create user"))?;

    if let Some(store_ids) = req.store_ids {
        for sid in store_ids {
            sqlx::query(
                "INSERT INTO store_assignments (user_id, store_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            )
            .bind(new_user_id)
            .bind(sid)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::from_db_err(e, "Assign store"))?;
        }
    }

    tx.commit().await?;
    let created = load_user_with_stores(&state.pool, new_user_id).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_user_role(
    State(state): State<AppState>,
    user: AuthUser,
    Path(user_id): Path<Uuid>,
    Json(req): Json<UpdateUserRoleRequest>,
) -> AppResult<Json<UserWithStores>> {
    user.require_admin()?;
    let role = validate_role(&req.role)?;

    if user_id == user.id && role != "ADMIN" {
        return Err(AppError::BadRequest(
            "You cannot remove your own administrator role".to_string(),
        ));
    }

    let updated = sqlx::query("UPDATE users SET role = $2 WHERE id = $1")
        .bind(user_id)
        .bind(&role)
        .execute(&state.pool)
        .await?;

    if updated.rows_affected() == 0 {
        return Err(AppError::NotFound("User not found".to_string()));
    }

    let profile = load_user_with_stores(&state.pool, user_id).await?;
    Ok(Json(profile))
}

pub async fn assign_user_stores(
    State(state): State<AppState>,
    user: AuthUser,
    Path(user_id): Path<Uuid>,
    Json(req): Json<AssignStoresRequest>,
) -> AppResult<Json<UserWithStores>> {
    user.require_admin()?;

    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id = $1)")
        .bind(user_id)
        .fetch_one(&state.pool)
        .await?;
    if !exists {
        return Err(AppError::NotFound("User not found".to_string()));
    }

    let mut tx = state.pool.begin().await?;
    sqlx::query("DELETE FROM store_assignments WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

    for store_id in req.store_ids {
        sqlx::query(
            "INSERT INTO store_assignments (user_id, store_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(user_id)
        .bind(store_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::from_db_err(e, "Assign store"))?;
    }

    tx.commit().await?;
    let profile = load_user_with_stores(&state.pool, user_id).await?;
    Ok(Json(profile))
}

pub async fn delete_user(
    State(state): State<AppState>,
    user: AuthUser,
    Path(user_id): Path<Uuid>,
) -> AppResult<StatusCode> {
    user.require_admin()?;

    if user_id == user.id {
        return Err(AppError::BadRequest(
            "You cannot delete your own account".to_string(),
        ));
    }

    let res = sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(user_id)
        .execute(&state.pool)
        .await?;

    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("User not found".to_string()));
    }

    Ok(StatusCode::NO_CONTENT)
}
