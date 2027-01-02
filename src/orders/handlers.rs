// HTTP handlers for order endpoints

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use uuid::Uuid;
use validator::Validate;

use crate::auth::middleware::AuthenticatedUser;
use crate::orders::{
    CreateOrderRequest, OrderError, OrderResponse, OrderStatus,
    UpdatePaymentRequest, UpdateStatusRequest,
};
use crate::pagination::PaginationQuery;

/// Query parameters for order history
#[derive(Debug, Deserialize)]
pub struct OrderHistoryQuery {
    /// Optional status filter
    pub status: Option<OrderStatus>,
    /// Optional page number (1-indexed)
    pub page: Option<u32>,
    /// Optional items per page (1-100)
    pub limit: Option<u32>,
}

/// Handler for POST /api/orders
/// Creates a new order for the authenticated user
#[utoipa::path(
    post,
    path = "/api/orders",
    request_body = CreateOrderRequest,
    responses(
        (status = 201, description = "Order created", body = OrderResponse),
        (status = 400, description = "Validation error"),
        (status = 401, description = "Unauthorized")
    ),
    tag = "orders",
    security(("bearer_auth" = []))
)]
pub async fn create_order_handler(
    State(state): State<crate::AppState>,
    user: AuthenticatedUser,
    Json(request): Json<CreateOrderRequest>,
) -> Result<(StatusCode, Json<OrderResponse>), OrderError> {
    // Validate request
    request
        .validate()
        .map_err(|e| OrderError::ValidationError(e.to_string()))?;

    // Create order
    let order = state
        .order_service
        .create_order(user.user_id, request)
        .await?;

    // Convert Order to OrderResponse
    let items = state
        .order_items_repo
        .find_by_order_id(order.id)
        .await?;

    let response = OrderResponse {
        id: order.id,
        user_id: order.user_id,
        status: order.status,
        payment_status: order.payment_status,
        total_price: order.total_price,
        items: items.into_iter().map(|item| item.into()).collect(),
        created_at: order.created_at,
        updated_at: order.updated_at,
    };

    Ok((StatusCode::CREATED, Json(response)))
}

/// Handler for GET /api/orders
/// Retrieves order history for the authenticated user
#[utoipa::path(
    get,
    path = "/api/orders",
    params(
        ("status" = Option<OrderStatus>, Query, description = "Optional order status filter"),
        ("page" = Option<u32>, Query, description = "Page number (1-indexed)"),
        ("limit" = Option<u32>, Query, description = "Items per page (1-100)")
    ),
    responses(
        (status = 200, description = "User orders", body = Vec<OrderResponse>),
        (status = 401, description = "Unauthorized")
    ),
    tag = "orders",
    security(("bearer_auth" = []))
)]
pub async fn get_order_history_handler(
    State(state): State<crate::AppState>,
    user: AuthenticatedUser,
    Query(query): Query<OrderHistoryQuery>,
) -> Result<Json<Vec<OrderResponse>>, OrderError> {
    let pagination = PaginationQuery {
        page: query.page.unwrap_or(1),
        limit: query.limit.unwrap_or(50),
    };
    pagination
        .validate()
        .map_err(|e| OrderError::ValidationError(e.to_string()))?;

    // Get user orders with optional status filter
    let orders = state
        .order_service
        .get_user_orders(user.user_id, query.status)
        .await?;

    Ok(Json(pagination.slice(orders)))
}

/// Handler for GET /api/orders/{order_id}
/// Retrieves a specific order by ID
#[utoipa::path(
    get,
    path = "/api/orders/{order_id}",
    params(("order_id" = Uuid, Path, description = "Order UUID")),
    responses(
        (status = 200, description = "Order details", body = OrderResponse),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Order not found")
    ),
    tag = "orders",
    security(("bearer_auth" = []))
)]
pub async fn get_order_by_id_handler(
    State(state): State<crate::AppState>,
    user: AuthenticatedUser,
    Path(order_id): Path<Uuid>,
) -> Result<Json<OrderResponse>, OrderError> {
    // Get order by ID (authorization check is done in service layer)
    let order = state
        .order_service
        .get_order_by_id(order_id, user.user_id)
        .await?;

    Ok(Json(order))
}

/// Handler for PATCH /api/orders/{order_id}/status
/// Updates the status of an order (Admin only — enforced by RequireRole::admin() on admin_routes)
#[utoipa::path(
    patch,
    path = "/api/orders/{order_id}/status",
    params(("order_id" = Uuid, Path, description = "Order UUID")),
    request_body = UpdateStatusRequest,
    responses(
        (status = 200, description = "Order status updated", body = OrderResponse),
        (status = 400, description = "Invalid status transition"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Admin required")
    ),
    tag = "orders",
    security(("bearer_auth" = []))
)]
pub async fn update_order_status_handler(
    State(state): State<crate::AppState>,
    _user: AuthenticatedUser,
    Path(order_id): Path<Uuid>,
    Json(request): Json<UpdateStatusRequest>,
) -> Result<Json<OrderResponse>, OrderError> {
    // Validate request
    request
        .validate()
        .map_err(|e| OrderError::ValidationError(e.to_string()))?;

    // Update order status
    let order = state
        .order_service
        .update_order_status(order_id, request.status)
        .await?;

    // Fetch order items to build response
    let items = state
        .order_items_repo
        .find_by_order_id(order.id)
        .await?;

    let response = OrderResponse {
        id: order.id,
        user_id: order.user_id,
        status: order.status,
        payment_status: order.payment_status,
        total_price: order.total_price,
        items: items.into_iter().map(|item| item.into()).collect(),
        created_at: order.created_at,
        updated_at: order.updated_at,
    };

    let order_id_str = order.id.to_string();
    let short_id: String = order_id_str.chars().take(8).collect();
    let status_text = request.status.to_string();
    let notif_service = state.notification_service.clone();
    let target_user = order.user_id;
    let body = format!("Order #{short_id} is now {status_text}.");
    tokio::spawn(async move {
        if let Err(e) = notif_service
            .notify_user(
                target_user,
                crate::notifications::NotificationKind::OrderStatus,
                "Order status updated",
                &body,
                Some("order"),
                Some(&order_id_str),
            )
            .await
        {
            tracing::warn!("Failed to emit order status notification: {:?}", e);
        }
    });

    Ok(Json(response))
}

/// Handler for PATCH /api/orders/{order_id}/payment
/// Updates the payment status of an order (Admin only — enforced by RequireRole::admin() on admin_routes)
#[utoipa::path(
    patch,
    path = "/api/orders/{order_id}/payment",
    params(("order_id" = Uuid, Path, description = "Order UUID")),
    request_body = UpdatePaymentRequest,
    responses(
        (status = 200, description = "Payment status updated", body = OrderResponse),
        (status = 400, description = "Validation error"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Admin required")
    ),
    tag = "orders",
    security(("bearer_auth" = []))
)]
pub async fn update_payment_status_handler(
    State(state): State<crate::AppState>,
    _user: AuthenticatedUser,
    Path(order_id): Path<Uuid>,
    Json(request): Json<UpdatePaymentRequest>,
) -> Result<Json<OrderResponse>, OrderError> {
    // Validate request
    request
        .validate()
        .map_err(|e| OrderError::ValidationError(e.to_string()))?;

    // Update payment status
    let order = state
        .order_service
        .update_payment_status(order_id, request.payment_status)
        .await?;

    // Fetch order items to build response
    let items = state
        .order_items_repo
        .find_by_order_id(order.id)
        .await?;

    let response = OrderResponse {
        id: order.id,
        user_id: order.user_id,
        status: order.status,
        payment_status: order.payment_status,
        total_price: order.total_price,
        items: items.into_iter().map(|item| item.into()).collect(),
        created_at: order.created_at,
        updated_at: order.updated_at,
    };

    let order_id_str = order.id.to_string();
    let short_id: String = order_id_str.chars().take(8).collect();
    let pay_text = request.payment_status.to_string();
    let notif_service = state.notification_service.clone();
    let target_user = order.user_id;
    let body = format!("Payment for order #{short_id} is now {pay_text}.");
    tokio::spawn(async move {
        if let Err(e) = notif_service
            .notify_user(
                target_user,
                crate::notifications::NotificationKind::OrderPayment,
                "Payment status updated",
                &body,
                Some("order"),
                Some(&order_id_str),
            )
            .await
        {
            tracing::warn!("Failed to emit payment notification: {:?}", e);
        }
    });

    Ok(Json(response))
}
