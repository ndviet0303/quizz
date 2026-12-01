use sqlx::PgPool;

#[sqlx::test(migrations = "./migrations")]
async fn migrations_apply(pool: PgPool) {
    let n: i64 = sqlx::query_scalar("select count(*) from _sqlx_migrations")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 7);
}
