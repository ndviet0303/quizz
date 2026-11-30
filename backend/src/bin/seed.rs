use exam_studio_api::{config::Config, seed::run_seed};
use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() {
    // The workspace .env lives one level above backend/.
    dotenvy::dotenv().ok();
    dotenvy::from_path("../.env").ok();

    let config = Config::from_env();
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&config.database_url)
        .await
        .expect("cannot connect to the database");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("migrations failed");

    match run_seed(&pool).await {
        Ok(true) => println!("seeded"),
        Ok(false) => println!("already seeded"),
        Err(e) => {
            eprintln!("seed failed: {e:?}");
            std::process::exit(1);
        }
    }
}
