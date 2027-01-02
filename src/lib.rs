pub mod auth;
pub mod db;
pub mod models;
pub mod query;
pub mod error;
pub mod validation;
pub mod reviews;
pub mod orders;
pub mod business_rules;
pub mod analytics;
pub mod config;
pub mod pagination;
pub mod favorites;
pub mod uploads;
pub mod notifications;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::Json,
    routing::{delete, get, patch, post, put},
    Router,
};
use sqlx::PgPool;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use models::{Coffee, CreateCoffee, UpdateCoffee};
use query::{QueryParams, QueryValidator};
use error::ApiError;
use validator::Validate;
use std::sync::Arc;

/// OpenAPI documentation structure
#[derive(OpenApi)]
#[openapi(
    paths(
        create_coffee,
        get_coffees_with_query,
        get_coffee_by_id,
        update_coffee,
        delete_coffee,
        get_favorite_coffee,
        auth::handlers::register_handler,
        auth::handlers::login_handler,
        auth::handlers::refresh_handler,
        auth::handlers::me_handler,
        orders::handlers::create_order_handler,
        orders::handlers::get_order_history_handler,
        orders::handlers::get_order_by_id_handler,
        orders::handlers::update_order_status_handler,
        orders::handlers::update_payment_status_handler,
        reviews::handlers::create_review_handler,
        reviews::handlers::update_review_handler,
        reviews::handlers::delete_review_handler,
        reviews::handlers::get_reviews_for_coffee_handler,
        favorites::list_favorites_handler,
        favorites::add_favorite_handler,
        favorites::remove_favorite_handler,
        favorites::clear_favorites_handler,
        uploads::upload_image_multipart_handler,
        uploads::upload_image_base64_handler,
        notifications::handlers::list_notifications_handler,
        notifications::handlers::unread_count_handler,
        notifications::handlers::mark_read_handler,
        notifications::handlers::mark_all_read_handler,
        notifications::handlers::delete_notification_handler,
        notifications::handlers::admin_create_notification_handler,
        business_rules::handlers::update_availability_handler,
        business_rules::handlers::get_availability_handler,
        business_rules::handlers::create_pricing_rule_handler,
        business_rules::handlers::update_pricing_rule_handler,
        business_rules::handlers::delete_pricing_rule_handler,
        business_rules::handlers::list_pricing_rules_handler,
        business_rules::handlers::update_loyalty_config_handler,
        business_rules::handlers::get_loyalty_config_handler,
        business_rules::handlers::update_prep_time_handler,
        business_rules::handlers::get_metrics_handler,
        analytics::openapi::sales_total,
        analytics::openapi::sales_by_period,
        analytics::openapi::sales_trends,
        analytics::openapi::coffees_most_ordered,
        analytics::openapi::coffees_highest_rated,
        analytics::openapi::coffees_trending,
        analytics::openapi::revenue_by_period,
        analytics::openapi::revenue_by_coffee,
        analytics::openapi::ratings_average,
        analytics::openapi::ratings_distribution,
        analytics::openapi::ratings_trends,
    ),
    components(
        schemas(
            Coffee, 
            CreateCoffee, 
            UpdateCoffee,
            auth::models::RegisterRequest,
            auth::models::LoginRequest,
            auth::models::RefreshRequest,
            auth::models::AuthResponse,
            auth::models::UserResponse,
            orders::models::OrderStatus,
            orders::models::PaymentStatus,
            orders::models::OrderItemRequest,
            orders::models::CreateOrderRequest,
            orders::models::UpdateStatusRequest,
            orders::models::UpdatePaymentRequest,
            orders::models::OrderItemResponse,
            orders::models::OrderResponse,
            reviews::models::CreateReviewRequest,
            reviews::models::UpdateReviewRequest,
            reviews::models::ReviewResponse,
            business_rules::types::AvailabilityStatus,
            business_rules::types::DiscountType,
            business_rules::types::PricingRuleType,
            business_rules::config_store::TimeRange,
            business_rules::config_store::CoffeeAvailability,
            business_rules::config_store::PricingRule,
            business_rules::config_store::LoyaltyConfig,
            business_rules::handlers::UpdateAvailabilityRequest,
            business_rules::handlers::CreatePricingRuleRequest,
            business_rules::handlers::UpdateLoyaltyConfigRequest,
            business_rules::handlers::UpdatePrepTimeRequest,
            uploads::UploadImageResponse,
            uploads::Base64UploadRequest,
            notifications::NotificationKind,
            notifications::NotificationResponse,
            notifications::NotificationListResponse,
            notifications::UnreadCountResponse,
            notifications::CreateNotificationRequest,
        )
    ),
    tags(
        (name = "coffees", description = "Coffee menu management endpoints"),
        (name = "auth", description = "Authentication and user management endpoints"),
        (name = "orders", description = "Order creation, history, and status endpoints"),
        (name = "reviews", description = "Coffee ratings and tasting reviews"),
        (name = "favorites", description = "Persistent per-user favorite coffees"),
        (name = "uploads", description = "Admin Cloudinary image uploads"),
        (name = "notifications", description = "Scalable per-user notification inbox and admin broadcasts"),
        (name = "business-rules", description = "Availability, dynamic pricing, loyalty, prep time, and metrics"),
        (name = "analytics", description = "Admin analytics: sales, popular coffees, revenue, and ratings")
    ),
    info(
        title = "Coffee Menu API",
        version = "1.0.0",
        description = "RESTful API for managing coffee menu items with JWT authentication",
        contact(
            name = "API Support",
            email = "support@coffeeapi.com"
        )
    ),
    modifiers(&SecurityAddon)
)]
struct ApiDoc;

/// Security scheme for Bearer token authentication
struct SecurityAddon;

impl utoipa::Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                utoipa::openapi::security::SecurityScheme::Http(
                    utoipa::openapi::security::HttpBuilder::new()
                        .scheme(utoipa::openapi::security::HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .build(),
                ),
            )
        }
    }
}

/// Application state shared across handlers
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub auth_service: Arc<auth::service::AuthService>,
    pub token_service: Arc<auth::token::TokenService>,
    pub review_service: reviews::ReviewService,
    pub order_service: orders::OrderService,
    pub order_items_repo: orders::OrderItemsRepository,
    pub business_rules_engine: Arc<business_rules::BusinessRulesEngine>,
    pub notification_service: notifications::NotificationService,
}

/// Handler for POST /api/coffees
/// Creates a new coffee product (Admin only)
#[utoipa::path(
    post,
    path = "/api/coffees",
    request_body = CreateCoffee,
    responses(
        (status = 201, description = "Coffee created successfully", body = Coffee),
        (status = 400, description = "Invalid input data", body = String, example = json!({"error": "Price must be a positive number"})),
        (status = 401, description = "Unauthorized - Missing or invalid token", body = String, example = json!({"error": "Missing authentication token"})),
        (status = 403, description = "Forbidden - Insufficient permissions", body = String, example = json!({"error": "Insufficient permissions: required Admin, but user has User"})),
        (status = 500, description = "Internal server error", body = String, example = json!({"error": "Database error"}))
    ),
    tag = "coffees",
    security(
        ("bearer_auth" = [])
    )
)]
async fn create_coffee(
    State(state): State<AppState>,
    Json(payload): Json<CreateCoffee>,
) -> Result<(StatusCode, Json<Coffee>), ApiError> {
    tracing::debug!("Creating new coffee: {}", payload.name);
    
    // Validate the request using validator crate
    payload.validate()?;

    // Check for duplicate coffee name
    if db::check_duplicate_coffee(&state.db, &payload.name).await? {
        tracing::warn!("Attempt to create duplicate coffee: {}", payload.name);
        return Err(ApiError::Conflict {
            message: format!("Coffee with name '{}' already exists", payload.name),
        });
    }

    // Insert coffee into database
    let coffee = sqlx::query_as::<_, Coffee>(
        r#"
        INSERT INTO coffees (image_url, name, coffee_type, price, rating)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id, image_url, name, coffee_type, price, rating
        "#,
    )
    .bind(&payload.image_url)
    .bind(&payload.name)
    .bind(&payload.coffee_type)
    .bind(payload.price)
    .bind(payload.rating)
    .fetch_one(&state.db)
    .await?;

    tracing::info!("Successfully created coffee with id: {}", coffee.id);
    Ok((StatusCode::CREATED, Json(coffee)))
}

/// Handler for GET /api/coffees
/// Handler for GET /api/coffees with query parameters
/// Supports search, filtering, sorting, and pagination
#[utoipa::path(
    get,
    path = "/api/coffees",
    params(
        ("search" = Option<String>, Query, description = "Search term for coffee name"),
        ("type_filter" = Option<String>, Query, description = "Filter by coffee type"),
        ("min_price" = Option<f64>, Query, description = "Minimum price filter"),
        ("max_price" = Option<f64>, Query, description = "Maximum price filter"),
        ("sort" = Option<String>, Query, description = "Sort field: price or rating"),
        ("order" = Option<String>, Query, description = "Sort order: asc or desc"),
        ("page" = Option<u32>, Query, description = "Page number (1-indexed)"),
        ("limit" = Option<u32>, Query, description = "Items per page")
    ),
    responses(
        (status = 200, description = "List of coffees matching query", body = Vec<Coffee>),
        (status = 400, description = "Invalid query parameters", body = String),
        (status = 500, description = "Internal server error", body = String)
    ),
    tag = "coffees"
)]
async fn get_coffees_with_query(
    Query(params): Query<QueryParams>,
    State(state): State<AppState>,
) -> Result<Json<Vec<Coffee>>, ApiError> {
    tracing::debug!("Fetching coffees with query parameters: {:?}", params);
    
    // 1. Validate query parameters (preserve the actual validation error message)
    let validated = QueryValidator::validate(params).map_err(|e| {
        let mut errors = validator::ValidationErrors::new();
        let mut err = validator::ValidationError::new("invalid_query");
        err.message = Some(std::borrow::Cow::Owned(e.message));
        errors.add("query", err);
        ApiError::ValidationError(errors)
    })?;
    
    // 2. Build SQL query
    let mut builder = query::SQLQueryBuilder::new();
    
    // Add filters based on validated params
    if let Some(search) = validated.search {
        builder.add_search_filter(&search);
    }
    if let Some(type_filter) = validated.type_filter {
        builder.add_type_filter(&type_filter);
    }
    builder.add_price_range(validated.min_price, validated.max_price);
    
    // Set sorting if specified
    if let Some(sort_field) = validated.sort_field {
        builder.set_sort(sort_field, validated.sort_order);
    }
    
    // Set pagination
    builder.set_pagination(validated.page, validated.limit);
    
    let (query_str, params) = builder.build();
    
    // 3. Execute query using sqlx with parameterized binding
    let mut query = sqlx::query_as::<_, Coffee>(&query_str);
    
    // Bind all parameters
    for param in params {
        query = query.bind(param);
    }
    
    // Execute query and handle database errors with HTTP 500
    let coffees = query
        .fetch_all(&state.db)
        .await?;
    
    tracing::debug!("Query returned {} coffees", coffees.len());
    
    // Return JSON array of Coffee items with HTTP 200
    Ok(Json(coffees))
}

/// Handler for GET /api/coffees/:id
/// Retrieves a specific coffee product by ID
#[utoipa::path(
    get,
    path = "/api/coffees/{id}",
    params(
        ("id" = i32, Path, description = "Coffee ID")
    ),
    responses(
        (status = 200, description = "Coffee found", body = Coffee),
        (status = 404, description = "Coffee not found", body = String, example = json!({"error": "Coffee with id 1 not found"})),
        (status = 500, description = "Internal server error", body = String, example = json!({"error": "Database error"}))
    ),
    tag = "coffees"
)]
async fn get_coffee_by_id(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<Coffee>, ApiError> {
    tracing::debug!("Fetching coffee with id: {}", id);
    
    let coffee = sqlx::query_as::<_, Coffee>(
        r#"
        SELECT id, image_url, name, coffee_type, price, rating
        FROM coffees
        WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| {
        tracing::debug!("Coffee with id {} not found", id);
        ApiError::NotFound {
            resource: "Coffee".to_string(),
            id: id.to_string(),
        }
    })?;

    tracing::debug!("Successfully retrieved coffee: {}", coffee.name);
    Ok(Json(coffee))
}

/// Handler for PUT /api/coffees/:id
/// Updates an existing coffee product (Admin only)
#[utoipa::path(
    put,
    path = "/api/coffees/{id}",
    params(
        ("id" = i32, Path, description = "Coffee ID")
    ),
    request_body = UpdateCoffee,
    responses(
        (status = 200, description = "Coffee updated successfully", body = Coffee),
        (status = 400, description = "Invalid input data", body = String, example = json!({"error": "Price must be a positive number"})),
        (status = 401, description = "Unauthorized - Missing or invalid token", body = String, example = json!({"error": "Missing authentication token"})),
        (status = 403, description = "Forbidden - Insufficient permissions", body = String, example = json!({"error": "Insufficient permissions: required Admin, but user has User"})),
        (status = 404, description = "Coffee not found", body = String, example = json!({"error": "Coffee with id 1 not found"})),
        (status = 500, description = "Internal server error", body = String, example = json!({"error": "Database error"}))
    ),
    tag = "coffees",
    security(
        ("bearer_auth" = [])
    )
)]
async fn update_coffee(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(payload): Json<UpdateCoffee>,
) -> Result<Json<Coffee>, ApiError> {
    tracing::debug!("Updating coffee with id: {}", id);
    
    // Validate the request using validator crate
    payload.validate()?;

    // Use a transaction to ensure atomicity of the multi-step update operation
    // This ensures that if any step fails, all changes are rolled back
    let mut tx = state.db.begin().await?;

    // Check if coffee exists within the transaction
    let existing = sqlx::query_as::<_, Coffee>(
        "SELECT id, image_url, name, coffee_type, price, rating FROM coffees WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        tracing::debug!("Coffee with id {} not found for update", id);
        ApiError::NotFound {
            resource: "Coffee".to_string(),
            id: id.to_string(),
        }
    })?;

    // If name is being updated and it's different from the current name, check for duplicates
    if let Some(ref new_name) = payload.name {
        if new_name != &existing.name {
            // Check for duplicates within the transaction
            let duplicate_exists: Option<bool> = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM coffees WHERE name = $1 AND id != $2)"
            )
            .bind(new_name)
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
            
            if duplicate_exists.unwrap_or(false) {
                tracing::warn!("Attempt to update coffee {} to duplicate name: {}", id, new_name);
                // Transaction will be automatically rolled back when tx is dropped
                return Err(ApiError::Conflict {
                    message: format!("Coffee with name '{}' already exists", new_name),
                });
            }
        }
    }

    // Update coffee with provided fields, keeping existing values for omitted fields
    let updated_coffee = sqlx::query_as::<_, Coffee>(
        r#"
        UPDATE coffees
        SET image_url = $1,
            name = $2,
            coffee_type = $3,
            price = $4,
            rating = $5
        WHERE id = $6
        RETURNING id, image_url, name, coffee_type, price, rating
        "#,
    )
    .bind(payload.image_url.unwrap_or(existing.image_url))
    .bind(payload.name.unwrap_or(existing.name))
    .bind(payload.coffee_type.unwrap_or(existing.coffee_type))
    .bind(payload.price.unwrap_or(existing.price))
    .bind(payload.rating.unwrap_or(existing.rating))
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;

    // Commit the transaction - if this fails, changes are rolled back
    tx.commit().await?;

    tracing::info!("Successfully updated coffee with id: {}", id);
    Ok(Json(updated_coffee))
}

/// Handler for DELETE /api/coffees/:id
/// Deletes a coffee product (Admin only)
#[utoipa::path(
    delete,
    path = "/api/coffees/{id}",
    params(
        ("id" = i32, Path, description = "Coffee ID")
    ),
    responses(
        (status = 204, description = "Coffee deleted successfully"),
        (status = 401, description = "Unauthorized - Missing or invalid token", body = String, example = json!({"error": "Missing authentication token"})),
        (status = 403, description = "Forbidden - Insufficient permissions", body = String, example = json!({"error": "Insufficient permissions: required Admin, but user has User"})),
        (status = 404, description = "Coffee not found", body = String, example = json!({"error": "Coffee with id 1 not found"})),
        (status = 500, description = "Internal server error", body = String, example = json!({"error": "Database error"}))
    ),
    tag = "coffees",
    security(
        ("bearer_auth" = [])
    )
)]
async fn delete_coffee(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<StatusCode, ApiError> {
    tracing::debug!("Deleting coffee with id: {}", id);
    
    let result = sqlx::query("DELETE FROM coffees WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await?;

    if result.rows_affected() == 0 {
        tracing::debug!("Coffee with id {} not found for deletion", id);
        return Err(ApiError::NotFound {
            resource: "Coffee".to_string(),
            id: id.to_string(),
        });
    }

    tracing::info!("Successfully deleted coffee with id: {}", id);
    Ok(StatusCode::NO_CONTENT)
}

/// Handler for GET /api/coffees/favorites/:id (Protected Endpoint Example)
/// Retrieves a specific coffee product by ID - requires authentication
/// This endpoint demonstrates how to use the AuthenticatedUser extractor
/// to protect routes and access authenticated user information
#[utoipa::path(
    get,
    path = "/api/coffees/favorites/{id}",
    params(
        ("id" = i32, Path, description = "Coffee ID")
    ),
    responses(
        (status = 200, description = "Coffee found", body = Coffee),
        (status = 401, description = "Unauthorized - Missing or invalid token", body = String, example = json!({"error": "Missing authentication token"})),
        (status = 404, description = "Coffee not found", body = String, example = json!({"error": "Coffee with id 1 not found"})),
        (status = 500, description = "Internal server error", body = String, example = json!({"error": "Database error"}))
    ),
    tag = "coffees",
    security(
        ("bearer_auth" = [])
    )
)]
async fn get_favorite_coffee(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    // AuthenticatedUser extractor automatically validates the JWT token
    // and extracts user information from the Authorization header
    user: auth::middleware::AuthenticatedUser,
) -> Result<Json<Coffee>, ApiError> {
    tracing::debug!(
        "User {} ({}) fetching favorite coffee with id: {}", 
        user.email, 
        user.user_id, 
        id
    );
    
    let coffee = sqlx::query_as::<_, Coffee>(
        r#"
        SELECT id, image_url, name, coffee_type, price, rating
        FROM coffees
        WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| {
        tracing::debug!("Coffee with id {} not found", id);
        ApiError::NotFound {
            resource: "Coffee".to_string(),
            id: id.to_string(),
        }
    })?;

    tracing::info!(
        "User {} successfully retrieved favorite coffee: {}", 
        user.email, 
        coffee.name
    );
    Ok(Json(coffee))
}

/// Creates the authentication router with all auth endpoints
fn create_auth_router() -> Router<AppState> {
    Router::new()
        .route("/api/auth/register", post(auth::handlers::register_handler))
        .route("/api/auth/login", post(auth::handlers::login_handler))
        .route("/api/auth/refresh", post(auth::handlers::refresh_handler))
        .route("/api/auth/me", get(auth::handlers::me_handler))
}

/// Creates and configures the application router
/// Maps all API endpoints to their handlers and adds CORS middleware
pub async fn create_router(
    db: PgPool,
    auth_service: Arc<auth::service::AuthService>,
    token_service: Arc<auth::token::TokenService>,
) -> Router {
    use tower_http::cors::CorsLayer;
    use axum::middleware::from_fn;

    // Initialize review service
    let review_repository = reviews::ReviewRepository::new(db.clone());
    let rating_calculator = reviews::RatingCalculator::new(review_repository.clone());
    let review_service = reviews::ReviewService::new(review_repository, rating_calculator);

    // Initialize business rules engine
    tracing::info!("Initializing business rules engine...");
    let business_rules_engine = Arc::new(business_rules::BusinessRulesEngine::new(db.clone()));
    
    // Warm up the cache
    tracing::info!("Warming business rules cache...");
    if let Err(e) = business_rules_engine.warm_cache().await {
        tracing::warn!("Failed to warm cache: {}. Continuing with cold cache.", e);
    }
    tracing::info!("Business rules engine initialized");

    // Initialize order service with business rules
    let orders_repo = orders::OrdersRepository::new(db.clone());
    let order_items_repo = orders::OrderItemsRepository::new(db.clone());
    let coffee_repo = orders::CoffeeRepository::new(db.clone());
    let order_service = orders::OrderService::with_business_rules(
        orders_repo,
        order_items_repo.clone(),
        coffee_repo,
        business_rules_engine.clone(),
    );

    // Initialize analytics router (/api/v1/admin/analytics)
    let analytics_orders_repo = analytics::repositories::OrdersAnalyticsRepository::new(db.clone());
    let analytics_reviews_repo = analytics::repositories::ReviewsAnalyticsRepository::new(db.clone());
    let sales_controller = Arc::new(analytics::controllers::SalesStatisticsController::new(
        Arc::new(analytics::services::SalesAggregationService::new(analytics_orders_repo.clone())),
    ));
    let popular_coffees_controller = Arc::new(analytics::controllers::PopularCoffeesController::new(
        Arc::new(analytics::services::PopularCoffeesService::new(
            analytics_orders_repo.clone(),
            analytics_reviews_repo.clone(),
        )),
        Arc::new(analytics::services::TrendCalculationService::new(analytics_orders_repo.clone())),
    ));
    let revenue_controller = Arc::new(analytics::controllers::RevenueReportsController::new(
        Arc::new(analytics::services::RevenueCalculationService::new(analytics_orders_repo)),
    ));
    let rating_insights_controller = Arc::new(analytics::controllers::RatingInsightsController::new(
        Arc::new(analytics::services::RatingAnalysisService::new(analytics_reviews_repo)),
    ));
    let analytics_router = analytics::create_analytics_router(
        sales_controller,
        popular_coffees_controller,
        revenue_controller,
        rating_insights_controller,
    );

    let notification_service = notifications::NotificationService::new(db.clone());
    let state = AppState { 
        db,
        auth_service,
        token_service: token_service.clone(),
        review_service,
        order_service,
        order_items_repo,
        business_rules_engine,
        notification_service,
    };

    // Configure CORS with explicit allowed origins (comma-separated via CORS_ALLOWED_ORIGINS)
    let allowed_origins: Vec<axum::http::HeaderValue> = std::env::var("CORS_ALLOWED_ORIGINS")
        .unwrap_or_else(|_| "http://localhost:3000,http://localhost:8080,http://127.0.0.1:3000,http://127.0.0.1:8080".to_string())
        .split(',')
        .filter_map(|o| {
            let trimmed = o.trim();
            if trimmed.is_empty() {
                None
            } else {
                trimmed.parse::<axum::http::HeaderValue>().ok()
            }
        })
        .collect();
    let cors = CorsLayer::new()
        .allow_origin(allowed_origins)
        .allow_methods([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::PUT,
            axum::http::Method::PATCH,
            axum::http::Method::DELETE,
            axum::http::Method::OPTIONS,
        ])
        .allow_headers([
            axum::http::header::AUTHORIZATION,
            axum::http::header::CONTENT_TYPE,
            axum::http::header::ACCEPT,
        ]);

    // Create protected admin routes with RequireRole middleware
    let admin_routes = Router::new()
        .route("/api/coffees", post(create_coffee))
        .route("/api/coffees/:id", put(update_coffee))
        .route("/api/coffees/:id", delete(delete_coffee))
        .route("/api/orders/:id/status", patch(orders::update_order_status_handler))
        .route("/api/orders/:id/payment", patch(orders::update_payment_status_handler))
        .route("/api/business-rules/availability", post(business_rules::handlers::update_availability_handler))
        .route("/api/business-rules/pricing", post(business_rules::handlers::create_pricing_rule_handler))
        .route("/api/business-rules/pricing/:id", put(business_rules::handlers::update_pricing_rule_handler))
        .route("/api/business-rules/pricing/:id", delete(business_rules::handlers::delete_pricing_rule_handler))
        .route("/api/business-rules/loyalty-config", put(business_rules::handlers::update_loyalty_config_handler))
        .route("/api/business-rules/prep-time/:id", put(business_rules::handlers::update_prep_time_handler))
        .route("/api/business-rules/metrics", get(business_rules::handlers::get_metrics_handler))
        .route("/api/uploads/image", post(uploads::upload_image_multipart_handler))
        .route("/api/uploads/image/base64", post(uploads::upload_image_base64_handler))
        .route("/api/admin/notifications", post(notifications::handlers::admin_create_notification_handler))
        .route_layer(from_fn(move |req, next| {
            let ts = token_service.clone();
            async move {
                auth::middleware::RequireRole::admin()
                    .with_token_service(ts)
                    .middleware(req, next)
                    .await
            }
        }));

    // Create protected user routes (authenticated users only)
    let user_routes = Router::new()
        .route("/api/reviews", post(reviews::create_review_handler))
        .route("/api/reviews/:id", put(reviews::update_review_handler))
        .route("/api/reviews/:id", delete(reviews::delete_review_handler))
        .route("/api/orders", post(orders::create_order_handler))
        .route("/api/orders", get(orders::get_order_history_handler))
        .route("/api/orders/:id", get(orders::get_order_by_id_handler))
        .route("/api/favorites", get(favorites::list_favorites_handler))
        .route("/api/favorites", delete(favorites::clear_favorites_handler))
        .route("/api/favorites/:coffee_id", post(favorites::add_favorite_handler))
        .route("/api/favorites/:coffee_id", delete(favorites::remove_favorite_handler))
        .route("/api/notifications", get(notifications::handlers::list_notifications_handler))
        .route("/api/notifications/unread-count", get(notifications::handlers::unread_count_handler))
        .route("/api/notifications/read-all", post(notifications::handlers::mark_all_read_handler))
        .route("/api/notifications/:id/read", patch(notifications::handlers::mark_read_handler))
        .route("/api/notifications/:id", delete(notifications::handlers::delete_notification_handler));

    // Create public routes (no authorization required)
    let public_routes = Router::new()
        .route("/api/coffees", get(get_coffees_with_query))
        .route("/api/coffees/:id", get(get_coffee_by_id))
        .route("/api/coffees/favorites/:id", get(get_favorite_coffee))
        .route("/api/coffees/:id/reviews", get(reviews::get_reviews_for_coffee_handler))
        .route("/api/business-rules/availability/:id", get(business_rules::handlers::get_availability_handler))
        .route("/api/business-rules/pricing", get(business_rules::handlers::list_pricing_rules_handler))
        .route("/api/business-rules/loyalty-config", get(business_rules::handlers::get_loyalty_config_handler));

    Router::new()
        // Swagger UI
        .merge(SwaggerUi::new("/swagger-ui")
            .url("/api-docs/openapi.json", ApiDoc::openapi()))
        // Merge admin and public routes
        .merge(admin_routes)
        .merge(user_routes)
        .merge(public_routes)
        // Authentication routes
        .merge(create_auth_router())
        .with_state(state)
        // Analytics routes (already carry their own controller states & admin auth middleware)
        .nest("/api/v1/admin/analytics", analytics_router)
        .layer(cors)
}


#[cfg(test)]
mod tests;

#[cfg(test)]
mod openapi_parity_tests {
    use super::ApiDoc;
    use utoipa::OpenApi;

    #[test]
    fn openapi_contains_all_core_domain_paths() {
        let doc = ApiDoc::openapi();
        let paths = &doc.paths.paths;
        let expected = [
            "/api/coffees",
            "/api/coffees/{id}",
            "/api/auth/register",
            "/api/auth/login",
            "/api/auth/refresh",
            "/api/auth/me",
            "/api/orders",
            "/api/orders/{order_id}",
            "/api/orders/{order_id}/status",
            "/api/orders/{order_id}/payment",
            "/api/reviews",
            "/api/reviews/{id}",
            "/api/coffees/{id}/reviews",
            "/api/favorites",
            "/api/favorites/{coffee_id}",
            "/api/uploads/image",
            "/api/uploads/image/base64",
            "/api/notifications",
            "/api/notifications/unread-count",
            "/api/notifications/read-all",
            "/api/notifications/{id}/read",
            "/api/notifications/{id}",
            "/api/admin/notifications",
            "/api/business-rules/pricing",
            "/api/business-rules/loyalty-config",
            "/api/business-rules/metrics",
            "/api/v1/admin/analytics/sales/total",
            "/api/v1/admin/analytics/revenue/by-coffee",
            "/api/v1/admin/analytics/ratings/average",
        ];
        for p in expected {
            assert!(
                paths.contains_key(p),
                "Missing expected OpenAPI path: {p}"
            );
        }
    }
}
