use coffee_api::{auth, create_router, db};
use std::sync::Arc;

#[tokio::main]
async fn main() {
    // Load environment variables from .env file
    dotenv::dotenv().ok();

    // Initialize tracing subscriber for logging
    // This enables the error!, warn!, info!, debug!, and trace! macros
    tracing_subscriber::fmt()
        .with_target(false)
        .with_level(true)
        .init();

    tracing::info!("Coffee API - Starting...");

    // Get configuration from environment variables
    let database_url = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set in environment");
    let jwt_secret = std::env::var("JWT_SECRET")
        .expect("JWT_SECRET must be set in environment");
    let host = std::env::var("HOST")
        .unwrap_or_else(|_| "0.0.0.0".to_string());
    let port = std::env::var("PORT")
        .unwrap_or_else(|_| "8080".to_string());

    // Create database connection pool
    tracing::info!("Connecting to database...");
    let db_pool = db::create_pool(&database_url)
        .await
        .expect("Failed to create database pool");

    // Run SQLx migrations on startup (fail fast so the server never runs on a broken schema)
    tracing::info!("Running database migrations...");
    sqlx::migrate!("./migrations")
        .run(&db_pool)
        .await
        .expect("Failed to run database migrations");
    tracing::info!("Migrations completed successfully");

    // Initialize authentication service
    tracing::info!("Initializing authentication service...");
    let token_service = Arc::new(auth::token::TokenService::new(jwt_secret));
    let password_service = auth::password::PasswordService;
    let user_repository = auth::repository::UserRepository::new(db_pool.clone());
    let token_repository = auth::repository::TokenRepository::new(db_pool.clone());
    let auth_service = Arc::new(auth::service::AuthService::new(
        user_repository,
        token_repository,
        password_service,
        (*token_service).clone(),
    ));
    tracing::info!("Authentication service initialized");

    // Create the application router
    let app = create_router(db_pool, auth_service, token_service).await;

    // Start the Axum server
    let addr = format!("{}:{}", host, port);
    tracing::info!("Starting server on {}", addr);
    
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("Failed to bind to address");

    tracing::info!("Coffee API is running on http://{}", addr);
    tracing::info!("Swagger UI available at http://{}/swagger-ui", addr);
    
    axum::serve(listener, app)
        .await
        .expect("Server error");
}

