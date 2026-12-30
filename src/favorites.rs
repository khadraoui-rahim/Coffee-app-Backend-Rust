//! Persistent per-user coffee favorites (runtime SQLx 0.8 queries).

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};

use crate::auth::middleware::AuthenticatedUser;
use crate::error::ApiError;
use crate::AppState;

/// List all coffee IDs favorited by the authenticated user.
/// GET /api/favorites
#[utoipa::path(
    get,
    path = "/api/favorites",
    responses(
        (status = 200, description = "List of favorited coffee IDs", body = Vec<i32>),
        (status = 401, description = "Unauthorized")
    ),
    tag = "favorites",
    security(("bearer_auth" = []))
)]
pub async fn list_favorites_handler(
    State(state): State<AppState>,
    user: AuthenticatedUser,
) -> Result<Json<Vec<i32>>, ApiError> {
    let ids: Vec<i32> = sqlx::query_scalar(
        "SELECT coffee_id FROM user_favorites WHERE user_id = $1 ORDER BY created_at DESC",
    )
    .bind(user.user_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to list favorites for user {}: {}", user.user_id, e);
        ApiError::DatabaseError(e)
    })?;

    Ok(Json(ids))
}

/// Add a coffee to the authenticated user's favorites.
/// POST /api/favorites/{coffee_id}
#[utoipa::path(
    post,
    path = "/api/favorites/{coffee_id}",
    params(("coffee_id" = i32, Path, description = "Coffee ID")),
    responses(
        (status = 204, description = "Added to favorites"),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Coffee not found")
    ),
    tag = "favorites",
    security(("bearer_auth" = []))
)]
pub async fn add_favorite_handler(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Path(coffee_id): Path<i32>,
) -> Result<StatusCode, ApiError> {
    let exists: Option<i32> = sqlx::query_scalar("SELECT id FROM coffees WHERE id = $1")
        .bind(coffee_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| {
            tracing::error!("Failed to check coffee {}: {}", coffee_id, e);
            ApiError::DatabaseError(e)
        })?;

    if exists.is_none() {
        return Err(ApiError::NotFound {
            resource: "coffee".to_string(),
            id: coffee_id.to_string(),
        });
    }

    sqlx::query(
        "INSERT INTO user_favorites (user_id, coffee_id) VALUES ($1, $2) ON CONFLICT (user_id, coffee_id) DO NOTHING",
    )
    .bind(user.user_id)
    .bind(coffee_id)
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(
            "Failed to add favorite {} for user {}: {}",
            coffee_id,
            user.user_id,
            e
        );
        ApiError::DatabaseError(e)
    })?;

    Ok(StatusCode::NO_CONTENT)
}

/// Remove a coffee from the authenticated user's favorites.
/// DELETE /api/favorites/{coffee_id}
#[utoipa::path(
    delete,
    path = "/api/favorites/{coffee_id}",
    params(("coffee_id" = i32, Path, description = "Coffee ID")),
    responses(
        (status = 204, description = "Removed from favorites"),
        (status = 401, description = "Unauthorized")
    ),
    tag = "favorites",
    security(("bearer_auth" = []))
)]
pub async fn remove_favorite_handler(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Path(coffee_id): Path<i32>,
) -> Result<StatusCode, ApiError> {
    sqlx::query("DELETE FROM user_favorites WHERE user_id = $1 AND coffee_id = $2")
        .bind(user.user_id)
        .bind(coffee_id)
        .execute(&state.db)
        .await
        .map_err(|e| {
            tracing::error!(
                "Failed to remove favorite {} for user {}: {}",
                coffee_id,
                user.user_id,
                e
            );
            ApiError::DatabaseError(e)
        })?;

    Ok(StatusCode::NO_CONTENT)
}

/// Clear all favorites for the authenticated user.
/// DELETE /api/favorites
#[utoipa::path(
    delete,
    path = "/api/favorites",
    responses(
        (status = 204, description = "All favorites cleared"),
        (status = 401, description = "Unauthorized")
    ),
    tag = "favorites",
    security(("bearer_auth" = []))
)]
pub async fn clear_favorites_handler(
    State(state): State<AppState>,
    user: AuthenticatedUser,
) -> Result<StatusCode, ApiError> {
    sqlx::query("DELETE FROM user_favorites WHERE user_id = $1")
        .bind(user.user_id)
        .execute(&state.db)
        .await
        .map_err(|e| {
            tracing::error!("Failed to clear favorites for user {}: {}", user.user_id, e);
            ApiError::DatabaseError(e)
        })?;

    Ok(StatusCode::NO_CONTENT)
}
