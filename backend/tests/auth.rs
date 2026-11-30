mod common;

use axum::{body::Body, http::Request};
use common::{app, call, register, send};
use exam_studio_api::{auth::jwt, config::Config};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

#[sqlx::test(migrations = "./migrations")]
async fn register_returns_201_user_token_and_cookie(pool: PgPool) {
    let app = app(pool);
    let r = call(
        &app,
        "POST",
        "/api/auth/register",
        None,
        Some(json!({"email": " An@Example.com ", "password": "secret123"})),
    )
    .await;
    assert_eq!(r.status, 201);
    assert_eq!(r.body["user"]["email"], "an@example.com");
    assert_eq!(r.body["user"]["display_name"], "An");
    assert!(!r.body["token"].as_str().unwrap().is_empty());
    assert!(r.body["user"].get("password_hash").is_none());
    let cookie = r.headers["set-cookie"].to_str().unwrap();
    assert!(cookie.starts_with("exam_studio_token="));
    assert!(cookie.contains("HttpOnly"));
    assert!(cookie.contains("SameSite=Lax"));
    assert!(cookie.contains("Path=/"));
    assert!(!cookie.contains("Secure"));
}

#[sqlx::test(migrations = "./migrations")]
async fn duplicate_email_is_409_in_any_case(pool: PgPool) {
    let app = app(pool);
    register(&app, "dup@example.com").await;
    let r = call(
        &app,
        "POST",
        "/api/auth/register",
        None,
        Some(json!({"email": "DUP@example.com", "password": "secret123"})),
    )
    .await;
    assert_eq!(r.status, 409);
    assert_eq!(r.body["error"]["code"], "conflict");
    assert_eq!(r.body["error"]["message"], "Email này đã được đăng ký.");
}

#[sqlx::test(migrations = "./migrations")]
async fn short_password_is_400(pool: PgPool) {
    let r = call(
        &app(pool),
        "POST",
        "/api/auth/register",
        None,
        Some(json!({"email": "a@b.co", "password": "short"})),
    )
    .await;
    assert_eq!(r.status, 400);
    assert_eq!(r.body["error"]["code"], "validation_error");
    assert_eq!(
        r.body["error"]["message"],
        "Mật khẩu phải có từ 8 đến 128 ký tự."
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn login_ok_and_wrong_password(pool: PgPool) {
    let app = app(pool);
    register(&app, "u@example.com").await;
    let ok = call(
        &app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({"email": "U@Example.com", "password": "secret123"})),
    )
    .await;
    assert_eq!(ok.status, 200);
    assert!(ok.body["token"].is_string());
    assert!(ok.headers.contains_key("set-cookie"));

    let bad = call(
        &app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({"email": "u@example.com", "password": "nope-nope"})),
    )
    .await;
    assert_eq!(bad.status, 401);
    assert_eq!(bad.body["error"]["code"], "unauthorized");
    assert_eq!(
        bad.body["error"]["message"],
        "Email hoặc mật khẩu không đúng."
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn logout_clears_cookie(pool: PgPool) {
    let app = app(pool);
    let r = call(&app, "POST", "/api/auth/logout", None, None).await;
    assert_eq!(r.status, 204);
    let cookie = r.headers["set-cookie"].to_str().unwrap();
    assert!(cookie.starts_with("exam_studio_token=;"));
    assert!(cookie.contains("Max-Age=0"));
    // the browser now sends no cookie
    assert_eq!(
        call(&app, "GET", "/api/auth/me", None, None).await.status,
        401
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn cookie_authenticates_and_bearer_wins(pool: PgPool) {
    let app = app(pool);
    let (token_a, id_a) = register(&app, "a@example.com").await;
    let (token_b, _) = register(&app, "b@example.com").await;

    let cookie_only = send(
        &app,
        Request::builder()
            .uri("/api/auth/me")
            .header("cookie", format!("exam_studio_token={token_b}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(cookie_only.status, 200);
    assert_eq!(cookie_only.body["email"], "b@example.com");

    let both = send(
        &app,
        Request::builder()
            .uri("/api/auth/me")
            .header("authorization", format!("Bearer {token_a}"))
            .header("cookie", format!("exam_studio_token={token_b}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(both.status, 200);
    assert_eq!(both.body["id"], id_a);
}

#[sqlx::test(migrations = "./migrations")]
async fn expired_token_is_401(pool: PgPool) {
    let app = app(pool);
    let (_, id) = register(&app, "e@example.com").await;
    let secret = Config::for_tests().jwt_secret;
    let expired = jwt::issue_at(id.parse().unwrap(), &secret, 1_000, 60);
    let r = call(&app, "GET", "/api/auth/me", Some(&expired), None).await;
    assert_eq!(r.status, 401);
    assert_eq!(r.body["error"]["code"], "unauthorized");
}

#[sqlx::test(migrations = "./migrations")]
async fn deleted_user_token_is_401(pool: PgPool) {
    let app = app(pool.clone());
    let (token, id) = register(&app, "gone@example.com").await;
    sqlx::query("delete from users where id = $1")
        .bind(id.parse::<Uuid>().unwrap())
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        call(&app, "GET", "/api/auth/me", Some(&token), None)
            .await
            .status,
        401
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn anonymous_boundary(pool: PgPool) {
    let app = app(pool);
    assert_eq!(
        call(&app, "GET", "/api/health", None, None).await.status,
        200
    );
    assert_eq!(
        call(&app, "GET", "/api/auth/me", None, None).await.status,
        401
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn eleventh_login_is_rate_limited(pool: PgPool) {
    let app = app(pool);
    for _ in 0..10 {
        let r = call(
            &app,
            "POST",
            "/api/auth/login",
            None,
            Some(json!({"email": "x@example.com", "password": "whatever1"})),
        )
        .await;
        assert_eq!(r.status, 401);
    }
    let r = call(
        &app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({"email": "x@example.com", "password": "whatever1"})),
    )
    .await;
    assert_eq!(r.status, 429);
    assert_eq!(r.body["error"]["code"], "rate_limited");
    let retry: u64 = r.headers["retry-after"].to_str().unwrap().parse().unwrap();
    assert!(retry >= 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn malformed_json_goes_through_app_error(pool: PgPool) {
    let r = send(
        &app(pool),
        Request::builder()
            .method("POST")
            .uri("/api/auth/login")
            .header("content-type", "application/json")
            .body(Body::from("{nope"))
            .unwrap(),
    )
    .await;
    assert_eq!(r.status, 400);
    assert_eq!(r.body["error"]["code"], "validation_error");
}

#[sqlx::test(migrations = "./migrations")]
async fn spoofed_forwarded_for_does_not_bypass_rate_limit(pool: PgPool) {
    let app = app(pool); // for_tests(): trust_proxy = false
    let mut last = 0;
    for i in 0..11 {
        let req = Request::builder()
            .method("POST")
            .uri("/api/auth/login")
            .header("content-type", "application/json")
            .header("x-forwarded-for", format!("10.0.0.{i}"))
            .body(Body::from(
                json!({"email": "x@example.com", "password": "whatever1"}).to_string(),
            ))
            .unwrap();
        last = send(&app, req).await.status.as_u16();
    }
    assert_eq!(last, 429);
}
