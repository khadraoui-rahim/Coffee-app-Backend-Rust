//! OpenAPI path annotations for `/api/v1/admin/analytics/*` endpoints.

#[allow(dead_code)]
#[utoipa::path(
    get,
    path = "/api/v1/admin/analytics/sales/total",
    params(
        ("startDate" = Option<String>, Query, description = "ISO 8601 start date"),
        ("endDate" = Option<String>, Query, description = "ISO 8601 end date")
    ),
    responses(
        (status = 200, description = "Total completed sales count"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Admin required")
    ),
    tag = "analytics",
    security(("bearer_auth" = []))
)]
pub fn sales_total() {}

#[allow(dead_code)]
#[utoipa::path(
    get,
    path = "/api/v1/admin/analytics/sales/by-period",
    params(
        ("period" = Option<String>, Query, description = "daily | weekly | monthly"),
        ("startDate" = Option<String>, Query, description = "ISO 8601 start date"),
        ("endDate" = Option<String>, Query, description = "ISO 8601 end date")
    ),
    responses((status = 200, description = "Sales aggregated by period")),
    tag = "analytics",
    security(("bearer_auth" = []))
)]
pub fn sales_by_period() {}

#[allow(dead_code)]
#[utoipa::path(
    get,
    path = "/api/v1/admin/analytics/sales/trends",
    params(
        ("startDate" = Option<String>, Query, description = "ISO 8601 start date"),
        ("endDate" = Option<String>, Query, description = "ISO 8601 end date")
    ),
    responses((status = 200, description = "Sales time-series trends")),
    tag = "analytics",
    security(("bearer_auth" = []))
)]
pub fn sales_trends() {}

#[allow(dead_code)]
#[utoipa::path(
    get,
    path = "/api/v1/admin/analytics/coffees/most-ordered",
    params(("limit" = Option<i32>, Query, description = "Max items (default 10)")),
    responses((status = 200, description = "Most ordered coffees")),
    tag = "analytics",
    security(("bearer_auth" = []))
)]
pub fn coffees_most_ordered() {}

#[allow(dead_code)]
#[utoipa::path(
    get,
    path = "/api/v1/admin/analytics/coffees/highest-rated",
    params(("limit" = Option<i32>, Query, description = "Max items (default 10)")),
    responses((status = 200, description = "Highest rated coffees")),
    tag = "analytics",
    security(("bearer_auth" = []))
)]
pub fn coffees_highest_rated() {}

#[allow(dead_code)]
#[utoipa::path(
    get,
    path = "/api/v1/admin/analytics/coffees/trending",
    params(("limit" = Option<i32>, Query, description = "Max items (default 10)")),
    responses((status = 200, description = "Trending coffees comparing periods")),
    tag = "analytics",
    security(("bearer_auth" = []))
)]
pub fn coffees_trending() {}

#[allow(dead_code)]
#[utoipa::path(
    get,
    path = "/api/v1/admin/analytics/revenue/by-period",
    params(("period" = Option<String>, Query, description = "daily | weekly | monthly")),
    responses((status = 200, description = "Revenue aggregated by period")),
    tag = "analytics",
    security(("bearer_auth" = []))
)]
pub fn revenue_by_period() {}

#[allow(dead_code)]
#[utoipa::path(
    get,
    path = "/api/v1/admin/analytics/revenue/by-coffee",
    responses((status = 200, description = "Revenue grouped by coffee")),
    tag = "analytics",
    security(("bearer_auth" = []))
)]
pub fn revenue_by_coffee() {}

#[allow(dead_code)]
#[utoipa::path(
    get,
    path = "/api/v1/admin/analytics/ratings/average",
    params(("coffeeId" = Option<i32>, Query, description = "Optional coffee filter")),
    responses((status = 200, description = "Average rating statistics")),
    tag = "analytics",
    security(("bearer_auth" = []))
)]
pub fn ratings_average() {}

#[allow(dead_code)]
#[utoipa::path(
    get,
    path = "/api/v1/admin/analytics/ratings/distribution",
    params(("coffeeId" = Option<i32>, Query, description = "Optional coffee filter")),
    responses((status = 200, description = "Rating counts grouped 1-5 stars")),
    tag = "analytics",
    security(("bearer_auth" = []))
)]
pub fn ratings_distribution() {}

#[allow(dead_code)]
#[utoipa::path(
    get,
    path = "/api/v1/admin/analytics/ratings/trends",
    params(("coffeeId" = Option<i32>, Query, description = "Optional coffee filter")),
    responses((status = 200, description = "Average rating trend over time")),
    tag = "analytics",
    security(("bearer_auth" = []))
)]
pub fn ratings_trends() {}
