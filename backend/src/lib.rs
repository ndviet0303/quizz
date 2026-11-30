pub mod auth;
pub mod config;
pub mod domain;
pub mod error;
pub mod extract;
pub mod models;
pub mod rate_limit;
pub mod routes;
pub mod seed;

use axum::{
    Json, Router,
    http::{HeaderValue, Method, header},
    routing::get,
};
use config::Config;
use rate_limit::RateLimiter;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::Arc;
use tower_http::{cors::CorsLayer, trace::TraceLayer};

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Config,
    pub limiter: Arc<RateLimiter>,
}

async fn health() -> Json<Value> {
    Json(json!({"status": "ok"}))
}

pub fn build_app(pool: PgPool, config: Config) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(
            config
                .frontend_origin
                .parse::<HeaderValue>()
                .expect("FRONTEND_ORIGIN must be a valid origin"),
        )
        .allow_credentials(true)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::PUT,
            Method::DELETE,
        ])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION]);

    let state = AppState {
        pool,
        config,
        limiter: Arc::new(RateLimiter::new()),
    };
    Router::new()
        .route("/api/health", get(health))
        .nest("/api/auth", auth::handlers::router())
        .merge(routes::subjects::router())
        .merge(routes::banks::router())
        .merge(routes::templates::router())
        .merge(routes::questions::router())
        .merge(routes::import_export::router())
        .merge(routes::sessions::router())
        .merge(routes::decks::router())
        .merge(routes::cards::router())
        .merge(routes::notes::router())
        .merge(routes::library::router())
        .merge(routes::documents::router())
        .merge(routes::orders::router())
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
