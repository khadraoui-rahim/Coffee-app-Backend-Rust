//! HTTP handlers for notifications (user inbox + admin send/broadcast).

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde_json::json;
use uuid::Uuid;

use crate::auth::middleware::AuthenticatedUser;
use crate::error::ApiError;
use crate::notifications::models::{
    CreateNotificationRequest, NotificationListResponse, NotificationQuery, UnreadCountResponse,
};
use crate::AppState;

/// GET /api/notifications
#[utoipa::path(
    get,
    path = "/api/notifications",
    params(
        ("unread_only" = Option<bool>, Query, description = "Only return unread notifications"),
        ("page" = Option<u32>, Query, description = "Page number (1-indexed)"),
        ("limit" = Option<u32>, Query, description = "Items per page (max 100)")
    ),
    responses(
        (status = 200, description = "Paginated notification inbox", body = NotificationListResponse),
        (status = 401, description = "Unauthorized")
    ),
    tag = "notifications",
    security(("bearer_auth" = []))
)]
pub async fn list_notifications_handler(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Query(query): Query<NotificationQuery>,
) -> Result<Json<NotificationListResponse>, ApiError> {
    let unread_only = query.unread_only.unwrap_or(false);
    let resp = state
        .notification_service
        .list_for_user(user.user_id, unread_only, query.page, query.limit)
        .await?;
    Ok(Json(resp))
}

/// GET /api/notifications/unread-count
#[utoipa::path(
    get,
    path = "/api/notifications/unread-count",
    responses(
        (status = 200, description = "Unread notification count", body = UnreadCountResponse),
        (status = 401, description = "Unauthorized")
    ),
    tag = "notifications",
    security(("bearer_auth" = []))
)]
pub async fn unread_count_handler(
    State(state): State<AppState>,
    user: AuthenticatedUser,
) -> Result<Json<UnreadCountResponse>, ApiError> {
    let unread_count = state.notification_service.unread_count(user.user_id).await?;
    Ok(Json(UnreadCountResponse { unread_count }))
}

/// PATCH /api/notifications/{id}/read
#[utoipa::path(
    patch,
    path = "/api/notifications/{id}/read",
    params(("id" = Uuid, Path, description = "Notification UUID")),
    responses(
        (status = 204, description = "Marked as read"),
        (status = 401, description = "Unauthorized")
    ),
    tag = "notifications",
    security(("bearer_auth" = []))
)]
pub async fn mark_read_handler(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state.notification_service.mark_read(user.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// POST /api/notifications/read-all
#[utoipa::path(
    post,
    path = "/api/notifications/read-all",
    responses(
        (status = 204, description = "All notifications marked read"),
        (status = 401, description = "Unauthorized")
    ),
    tag = "notifications",
    security(("bearer_auth" = []))
)]
pub async fn mark_all_read_handler(
    State(state): State<AppState>,
    user: AuthenticatedUser,
) -> Result<StatusCode, ApiError> {
    state
        .notification_service
        .mark_all_read(user.user_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// DELETE /api/notifications/{id}
#[utoipa::path(
    delete,
    path = "/api/notifications/{id}",
    params(("id" = Uuid, Path, description = "Notification UUID")),
    responses(
        (status = 204, description = "Notification deleted"),
        (status = 401, description = "Unauthorized")
    ),
    tag = "notifications",
    security(("bearer_auth" = []))
)]
pub async fn delete_notification_handler(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state
        .notification_service
        .delete_notification(user.user_id, id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// POST /api/admin/notifications (Admin: direct user notification or broadcast to all)
#[utoipa::path(
    post,
    path = "/api/admin/notifications",
    request_body = CreateNotificationRequest,
    responses(
        (status = 201, description = "Notification(s) created"),
        (status = 400, description = "Validation error"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Admin required")
    ),
    tag = "notifications",
    security(("bearer_auth" = []))
)]
pub async fn admin_create_notification_handler(
    State(state): State<AppState>,
    _admin: AuthenticatedUser,
    Json(req): Json<CreateNotificationRequest>,
) -> Result<(StatusCode, Json<serde_json::Value>), ApiError> {
    let title = req.title.trim();
    let body = req.body.trim();
    if title.is_empty() || body.is_empty() {
        return Err(ApiError::BadRequest("title and body are required".into()));
    }

    match req.user_id {
        Some(uid) => {
            let item = state
                .notification_service
                .notify_user(
                    uid,
                    req.kind,
                    title,
                    body,
                    req.entity_type.as_deref(),
                    req.entity_id.as_deref(),
                )
                .await?;
            Ok((StatusCode::CREATED, Json(json!({ "sent": 1, "item": item }))))
        }
        None => {
            let sent = state
                .notification_service
                .broadcast_all(
                    req.kind,
                    title,
                    body,
                    req.entity_type.as_deref(),
                    req.entity_id.as_deref(),
                )
                .await?;
            Ok((StatusCode::CREATED, Json(json!({ "sent": sent }))))
        }
    }
}
