// HTTP handlers for business rules management endpoints

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::json;
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::auth::middleware::AuthenticatedUser;
use crate::business_rules::{
    AvailabilityStatus, BusinessRulesError, CoffeeAvailability, DiscountType, LoyaltyConfig,
    PricingRule, PricingRuleType, TimeRange,
};

/// Request DTO for updating coffee availability
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UpdateAvailabilityRequest {
    pub coffee_id: i32,
    pub status: AvailabilityStatus,
    pub reason: Option<String>,
    pub available_from: Option<DateTime<Utc>>,
    pub available_until: Option<DateTime<Utc>>,
}

/// Request DTO for creating/updating a pricing rule
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct CreatePricingRuleRequest {
    pub rule_type: PricingRuleType,
    pub description: Option<String>,
    pub discount_type: DiscountType,
    #[schema(value_type = String, example = "10.0")]
    pub discount_value: Decimal,
    pub priority: i32,
    pub valid_from: Option<DateTime<Utc>>,
    pub valid_until: Option<DateTime<Utc>>,
    pub coffee_ids: Option<Vec<i32>>,
    pub time_ranges: Option<Vec<TimeRange>>,
    pub min_quantity: Option<u32>,
}

/// Request DTO for updating loyalty configuration
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UpdateLoyaltyConfigRequest {
    #[validate(range(min = 0.0))]
    pub points_per_dollar: f64,
    pub bonus_multipliers: Option<serde_json::Value>,
}

/// Request DTO for updating prep time configuration
#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UpdatePrepTimeRequest {
    #[validate(range(min = 1))]
    pub base_minutes: i32,
    #[validate(range(min = 0))]
    pub per_additional_item: i32,
}

fn build_rule_config_json(req: &CreatePricingRuleRequest) -> serde_json::Value {
    match req.rule_type {
        PricingRuleType::TimeBased => json!({
            "time_ranges": req.time_ranges.clone().unwrap_or_default(),
            "discount_type": req.discount_type,
            "discount_value": req.discount_value,
            "description": req.description,
        }),
        PricingRuleType::QuantityBased => json!({
            "min_quantity": req.min_quantity.unwrap_or(1),
            "discount_type": req.discount_type,
            "discount_value": req.discount_value,
            "description": req.description,
        }),
        PricingRuleType::Promotional => json!({
            "discount_type": req.discount_type,
            "discount_value": req.discount_value,
            "description": req.description,
        }),
    }
}

/// Handler for POST /api/business-rules/availability (Admin only)
#[utoipa::path(
    post,
    path = "/api/business-rules/availability",
    request_body = UpdateAvailabilityRequest,
    responses(
        (status = 200, description = "Availability updated", body = CoffeeAvailability),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Admin required")
    ),
    tag = "business-rules",
    security(("bearer_auth" = []))
)]
pub async fn update_availability_handler(
    State(state): State<crate::AppState>,
    _user: AuthenticatedUser,
    Json(request): Json<UpdateAvailabilityRequest>,
) -> Result<(StatusCode, Json<CoffeeAvailability>), BusinessRulesError> {
    request.validate()?;
    let store = state.business_rules_engine.config_store();
    let saved = sqlx::query_as::<_, CoffeeAvailability>(
        r#"
        INSERT INTO coffee_availability (coffee_id, status, reason, available_from, available_until, updated_at)
        VALUES ($1, $2, $3, $4, $5, NOW())
        ON CONFLICT (coffee_id)
        DO UPDATE SET
            status = $2,
            reason = $3,
            available_from = $4,
            available_until = $5,
            updated_at = NOW()
        RETURNING coffee_id, status, reason, available_from, available_until, updated_at
        "#,
    )
    .bind(request.coffee_id)
    .bind(request.status)
    .bind(request.reason)
    .bind(request.available_from)
    .bind(request.available_until)
    .fetch_one(store.pool())
    .await?;

    store.invalidate_cache("availability").await;
    Ok((StatusCode::OK, Json(saved)))
}

/// Handler for GET /api/business-rules/availability/:coffee_id
#[utoipa::path(
    get,
    path = "/api/business-rules/availability/{coffee_id}",
    params(("coffee_id" = i32, Path, description = "Coffee ID")),
    responses(
        (status = 200, description = "Coffee availability status", body = CoffeeAvailability)
    ),
    tag = "business-rules"
)]
pub async fn get_availability_handler(
    State(state): State<crate::AppState>,
    Path(coffee_id): Path<i32>,
) -> Result<Json<CoffeeAvailability>, BusinessRulesError> {
    let rules = state
        .business_rules_engine
        .config_store()
        .get_availability_rules()
        .await?;
    let availability = rules.get(&coffee_id).cloned().unwrap_or(CoffeeAvailability {
        coffee_id,
        status: AvailabilityStatus::Available,
        reason: None,
        available_from: None,
        available_until: None,
        updated_at: Utc::now(),
    });
    Ok(Json(availability))
}

/// Handler for POST /api/business-rules/pricing (Admin only)
#[utoipa::path(
    post,
    path = "/api/business-rules/pricing",
    request_body = CreatePricingRuleRequest,
    responses(
        (status = 201, description = "Pricing rule created", body = PricingRule),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Admin required")
    ),
    tag = "business-rules",
    security(("bearer_auth" = []))
)]
pub async fn create_pricing_rule_handler(
    State(state): State<crate::AppState>,
    _user: AuthenticatedUser,
    Json(request): Json<CreatePricingRuleRequest>,
) -> Result<(StatusCode, Json<PricingRule>), BusinessRulesError> {
    request.validate()?;
    let store = state.business_rules_engine.config_store();
    let rule_config = build_rule_config_json(&request);
    let valid_from = request.valid_from.unwrap_or_else(Utc::now);

    let rule = sqlx::query_as::<_, PricingRule>(
        r#"
        INSERT INTO pricing_rules (rule_type, priority, rule_config, coffee_ids, is_active, valid_from, valid_until)
        VALUES ($1, $2, $3, $4, true, $5, $6)
        RETURNING rule_id, rule_type, priority, rule_config, coffee_ids, is_active, valid_from, valid_until
        "#,
    )
    .bind(request.rule_type)
    .bind(request.priority)
    .bind(rule_config)
    .bind(request.coffee_ids)
    .bind(valid_from)
    .bind(request.valid_until)
    .fetch_one(store.pool())
    .await?;

    store.invalidate_cache("pricing").await;
    Ok((StatusCode::CREATED, Json(rule)))
}

/// Handler for PUT /api/business-rules/pricing/:rule_id (Admin only)
#[utoipa::path(
    put,
    path = "/api/business-rules/pricing/{rule_id}",
    params(("rule_id" = Uuid, Path, description = "Pricing rule UUID")),
    request_body = CreatePricingRuleRequest,
    responses(
        (status = 200, description = "Pricing rule updated", body = PricingRule),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Admin required"),
        (status = 404, description = "Rule not found")
    ),
    tag = "business-rules",
    security(("bearer_auth" = []))
)]
pub async fn update_pricing_rule_handler(
    State(state): State<crate::AppState>,
    _user: AuthenticatedUser,
    Path(rule_id): Path<Uuid>,
    Json(request): Json<CreatePricingRuleRequest>,
) -> Result<Json<PricingRule>, BusinessRulesError> {
    request.validate()?;
    let store = state.business_rules_engine.config_store();
    let rule_config = build_rule_config_json(&request);
    let valid_from = request.valid_from.unwrap_or_else(Utc::now);

    let rule = sqlx::query_as::<_, PricingRule>(
        r#"
        UPDATE pricing_rules
        SET rule_type = $1,
            priority = $2,
            rule_config = $3,
            coffee_ids = $4,
            valid_from = $5,
            valid_until = $6,
            updated_at = NOW()
        WHERE rule_id = $7
        RETURNING rule_id, rule_type, priority, rule_config, coffee_ids, is_active, valid_from, valid_until
        "#,
    )
    .bind(request.rule_type)
    .bind(request.priority)
    .bind(rule_config)
    .bind(request.coffee_ids)
    .bind(valid_from)
    .bind(request.valid_until)
    .bind(rule_id)
    .fetch_optional(store.pool())
    .await?
    .ok_or_else(|| BusinessRulesError::ConfigurationNotFound(format!("pricing_rule {}", rule_id)))?;

    store.invalidate_cache("pricing").await;
    Ok(Json(rule))
}

/// Handler for DELETE /api/business-rules/pricing/:rule_id (Admin only)
#[utoipa::path(
    delete,
    path = "/api/business-rules/pricing/{rule_id}",
    params(("rule_id" = Uuid, Path, description = "Pricing rule UUID")),
    responses(
        (status = 204, description = "Pricing rule deactivated"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Admin required"),
        (status = 404, description = "Rule not found")
    ),
    tag = "business-rules",
    security(("bearer_auth" = []))
)]
pub async fn delete_pricing_rule_handler(
    State(state): State<crate::AppState>,
    _user: AuthenticatedUser,
    Path(rule_id): Path<Uuid>,
) -> Result<StatusCode, BusinessRulesError> {
    let store = state.business_rules_engine.config_store();
    let result = sqlx::query(
        "UPDATE pricing_rules SET is_active = false, updated_at = NOW() WHERE rule_id = $1",
    )
    .bind(rule_id)
    .execute(store.pool())
    .await?;

    if result.rows_affected() == 0 {
        return Err(BusinessRulesError::ConfigurationNotFound(format!(
            "pricing_rule {}",
            rule_id
        )));
    }
    store.invalidate_cache("pricing").await;
    Ok(StatusCode::NO_CONTENT)
}

/// Handler for GET /api/business-rules/pricing
#[utoipa::path(
    get,
    path = "/api/business-rules/pricing",
    responses(
        (status = 200, description = "Active pricing rules", body = Vec<PricingRule>)
    ),
    tag = "business-rules"
)]
pub async fn list_pricing_rules_handler(
    State(state): State<crate::AppState>,
) -> Result<Json<Vec<PricingRule>>, BusinessRulesError> {
    let rules = state
        .business_rules_engine
        .config_store()
        .get_pricing_rules()
        .await?;
    Ok(Json(rules))
}

/// Handler for PUT /api/business-rules/loyalty-config (Admin only)
#[utoipa::path(
    put,
    path = "/api/business-rules/loyalty-config",
    request_body = UpdateLoyaltyConfigRequest,
    responses(
        (status = 200, description = "Loyalty config updated", body = LoyaltyConfig),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Admin required")
    ),
    tag = "business-rules",
    security(("bearer_auth" = []))
)]
pub async fn update_loyalty_config_handler(
    State(state): State<crate::AppState>,
    _user: AuthenticatedUser,
    Json(request): Json<UpdateLoyaltyConfigRequest>,
) -> Result<Json<LoyaltyConfig>, BusinessRulesError> {
    request.validate()?;
    let store = state.business_rules_engine.config_store();
    let points_per_dollar = Decimal::try_from(request.points_per_dollar)
        .map_err(|e| BusinessRulesError::InvalidConfiguration(e.to_string()))?;
    let multipliers = request.bonus_multipliers.unwrap_or_else(|| json!({}));

    sqlx::query(
        r#"
        INSERT INTO loyalty_config (config_id, points_per_dollar, bonus_multipliers, updated_at)
        VALUES (1, $1, $2, NOW())
        ON CONFLICT (config_id)
        DO UPDATE SET
            points_per_dollar = $1,
            bonus_multipliers = $2,
            updated_at = NOW()
        "#,
    )
    .bind(points_per_dollar)
    .bind(multipliers)
    .execute(store.pool())
    .await?;

    store.invalidate_cache("loyalty").await;
    let updated = store.get_loyalty_config().await?;
    Ok(Json(updated))
}

/// Handler for GET /api/business-rules/loyalty-config
#[utoipa::path(
    get,
    path = "/api/business-rules/loyalty-config",
    responses(
        (status = 200, description = "Current loyalty config", body = LoyaltyConfig)
    ),
    tag = "business-rules"
)]
pub async fn get_loyalty_config_handler(
    State(state): State<crate::AppState>,
) -> Result<Json<LoyaltyConfig>, BusinessRulesError> {
    let config = state
        .business_rules_engine
        .config_store()
        .get_loyalty_config()
        .await?;
    Ok(Json(config))
}

/// Handler for PUT /api/business-rules/prep-time/:coffee_id (Admin only)
#[utoipa::path(
    put,
    path = "/api/business-rules/prep-time/{coffee_id}",
    params(("coffee_id" = i32, Path, description = "Coffee ID")),
    request_body = UpdatePrepTimeRequest,
    responses(
        (status = 204, description = "Prep time config updated"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Admin required")
    ),
    tag = "business-rules",
    security(("bearer_auth" = []))
)]
pub async fn update_prep_time_handler(
    State(state): State<crate::AppState>,
    _user: AuthenticatedUser,
    Path(coffee_id): Path<i32>,
    Json(request): Json<UpdatePrepTimeRequest>,
) -> Result<StatusCode, BusinessRulesError> {
    request.validate()?;
    let store = state.business_rules_engine.config_store();
    sqlx::query(
        r#"
        INSERT INTO prep_time_config (coffee_id, base_minutes, per_additional_item, updated_at)
        VALUES ($1, $2, $3, NOW())
        ON CONFLICT (coffee_id)
        DO UPDATE SET
            base_minutes = $2,
            per_additional_item = $3,
            updated_at = NOW()
        "#,
    )
    .bind(coffee_id)
    .bind(request.base_minutes)
    .bind(request.per_additional_item)
    .execute(store.pool())
    .await?;

    store.invalidate_cache("prep_time").await;
    Ok(StatusCode::NO_CONTENT)
}

/// Handler for GET /api/business-rules/metrics (Admin only)
#[utoipa::path(
    get,
    path = "/api/business-rules/metrics",
    responses(
        (status = 200, description = "Business rules cache and latency metrics"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Admin required")
    ),
    tag = "business-rules",
    security(("bearer_auth" = []))
)]
pub async fn get_metrics_handler(
    State(state): State<crate::AppState>,
) -> Result<Json<serde_json::Value>, BusinessRulesError> {
    let summary = state.business_rules_engine.metrics().summary();

    Ok(Json(json!({
        "cache": {
            "hit_rate": format!("{:.1}%", summary.cache_hit_rate * 100.0),
            "hits": summary.cache_hits,
            "misses": summary.cache_misses,
        },
        "availability": {
            "checks": summary.availability_checks,
            "avg_time_ms": format!("{:.2}", summary.avg_availability_time_ms),
            "slow_operations": summary.slow_availability_checks,
        },
        "pricing": {
            "calculations": summary.pricing_calculations,
            "avg_time_ms": format!("{:.2}", summary.avg_pricing_time_ms),
            "slow_operations": summary.slow_pricing_calculations,
        },
        "prep_time": {
            "estimates": summary.prep_time_estimates,
            "avg_time_ms": format!("{:.2}", summary.avg_prep_time_ms),
            "slow_operations": summary.slow_prep_time_estimates,
        },
        "loyalty": {
            "calculations": summary.loyalty_calculations,
            "avg_time_ms": format!("{:.2}", summary.avg_loyalty_time_ms),
            "slow_operations": summary.slow_loyalty_calculations,
        },
    })))
}
