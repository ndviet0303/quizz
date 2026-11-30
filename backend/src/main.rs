use exam_studio_api::{build_app, config::Config};
use sqlx::postgres::PgPoolOptions;
use std::net::SocketAddr;

#[tokio::main]
async fn main() {
    // The workspace .env lives one level above backend/.
    dotenvy::dotenv().ok();
    dotenvy::from_path("../.env").ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,tower_http=info".into()),
        )
        .init();

    let config = Config::from_env();
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&config.database_url)
        .await
        .expect("cannot connect to the database");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("migrations failed");

    let addr = format!("0.0.0.0:{}", config.port);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("cannot bind port");
    tracing::info!("listening on {addr}");
    axum::serve(
        listener,
        build_app(pool, config).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .expect("server error");
}
