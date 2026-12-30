// HTTP handlers for review endpoints

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use validator::Validate;

use crate::auth::middleware::AuthenticatedUser;
use crate::pagination::PaginationQuery;
use crate::reviews::{
    error::ErrorResponse,
    models::{CreateReviewRequest, ReviewResponse, UpdateReviewRequest},
    ServiceError,
};
use crate::AppState;

/// Create a new review
/// POST /api/reviews
#[utoipa::path(
    post,
    path = "/api/reviews",
    request_body = CreateReviewRequest,
    responses(
        (status = 201, description = "Review created", body = ReviewResponse),
        (status = 400, description = "Validation error"),
        (status = 401, description = "Unauthorized"),
        (status = 409, description = "Duplicate review")
    ),
    tag = "reviews",
    security(("bearer_auth" = []))
)]
pub async fn create_review_handler(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Json(request): Json<CreateReviewRequest>,
) -> Result<(StatusCode, Json<ReviewResponse>), ErrorResponse> {
    // Validate request
    request
        .validate()
        .map_err(|e| ServiceError::ValidationError(e.to_string()))?;

    // Create review
    let review = state.review_service.create_review(user.user_id, request).await?;

    // Convert to response
    let response = ReviewResponse {
        id: review.id,
        user_id: review.user_id,
        coffee_id: review.coffee_id,
        rating: review.rating,
        comment: review.comment,
        created_at: review.created_at,
        updated_at: review.updated_at,
    };

    Ok((StatusCode::CREATED, Json(response)))
}

/// Update an existing review
/// PUT /api/reviews/{id}
#[utoipa::path(
    put,
    path = "/api/reviews/{id}",
    params(("id" = i32, Path, description = "Review ID")),
    request_body = UpdateReviewRequest,
    responses(
        (status = 200, description = "Review updated", body = ReviewResponse),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Review not found")
    ),
    tag = "reviews",
    security(("bearer_auth" = []))
)]
pub async fn update_review_handler(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Path(review_id): Path<i32>,
    Json(request): Json<UpdateReviewRequest>,
) -> Result<Json<ReviewResponse>, ErrorResponse> {
    // Validate request
    request
        .validate()
        .map_err(|e| ServiceError::ValidationError(e.to_string()))?;

    // Update review
    let review = state.review_service
        .update_review(review_id, user.user_id, request)
        .await?;

    // Convert to response
    let response = ReviewResponse {
        id: review.id,
        user_id: review.user_id,
        coffee_id: review.coffee_id,
        rating: review.rating,
        comment: review.comment,
        created_at: review.created_at,
        updated_at: review.updated_at,
    };

    Ok(Json(response))
}

/// Delete a review
/// DELETE /api/reviews/{id}
#[utoipa::path(
    delete,
    path = "/api/reviews/{id}",
    params(("id" = i32, Path, description = "Review ID")),
    responses(
        (status = 204, description = "Review deleted"),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Review not found")
    ),
    tag = "reviews",
    security(("bearer_auth" = []))
)]
pub async fn delete_review_handler(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Path(review_id): Path<i32>,
) -> Result<StatusCode, ErrorResponse> {
    // Delete review
    state.review_service.delete_review(review_id, user.user_id).await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Get all reviews for a coffee
/// GET /api/coffees/{id}/reviews
#[utoipa::path(
    get,
    path = "/api/coffees/{id}/reviews",
    params(
        ("id" = i32, Path, description = "Coffee ID"),
        ("page" = Option<u32>, Query, description = "Page number (1-indexed)"),
        ("limit" = Option<u32>, Query, description = "Items per page (1-100)")
    ),
    responses(
        (status = 200, description = "Coffee reviews", body = Vec<ReviewResponse>)
    ),
    tag = "reviews"
)]
pub async fn get_reviews_for_coffee_handler(
    State(state): State<AppState>,
    Path(coffee_id): Path<i32>,
    Query(pagination): Query<PaginationQuery>,
) -> Result<Json<Vec<ReviewResponse>>, ErrorResponse> {
    pagination
        .validate()
        .map_err(|e| ServiceError::ValidationError(e.to_string()))?;

    // Get reviews
    let reviews = state.review_service.get_reviews_for_coffee(coffee_id).await?;

    // Convert to responses
    let responses: Vec<ReviewResponse> = pagination
        .slice(reviews)
        .into_iter()
        .map(|review| ReviewResponse {
            id: review.id,
            user_id: review.user_id,
            coffee_id: review.coffee_id,
            rating: review.rating,
            comment: review.comment,
            created_at: review.created_at,
            updated_at: review.updated_at,
        })
        .collect();

    Ok(Json(responses))
}
