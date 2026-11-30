#![allow(dead_code)]

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode},
};
use exam_studio_api::{build_app, config::Config};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

pub fn app(pool: PgPool) -> Router {
    build_app(pool, Config::for_tests())
}

pub struct Resp {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Value,
    pub raw: Vec<u8>,
}

pub async fn send(app: &Router, req: Request<Body>) -> Resp {
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let raw = res.into_body().collect().await.unwrap().to_bytes().to_vec();
    let body = serde_json::from_slice(&raw).unwrap_or(Value::Null);
    Resp {
        status,
        headers,
        body,
        raw,
    }
}

/// JSON request, optionally authenticated with a Bearer token.
pub async fn call(
    app: &Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> Resp {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        b = b.header("authorization", format!("Bearer {t}"));
    }
    let req = match body {
        Some(j) => b
            .header("content-type", "application/json")
            .body(Body::from(j.to_string())),
        None => b.body(Body::empty()),
    }
    .unwrap();
    send(app, req).await
}

/// Registers a user and returns `(token, user_id)`.
pub async fn register(app: &Router, email: &str) -> (String, String) {
    let r = call(
        app,
        "POST",
        "/api/auth/register",
        None,
        Some(json!({"email": email, "password": "secret123"})),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    (
        r.body["token"].as_str().unwrap().to_string(),
        r.body["user"]["id"].as_str().unwrap().to_string(),
    )
}

/// Multipart upload with a `file` part and extra text fields.
pub async fn upload(
    app: &Router,
    uri: &str,
    token: &str,
    filename: &str,
    bytes: &[u8],
    fields: &[(&str, &str)],
) -> Resp {
    let boundary = "XBOUNDARYX";
    let mut body: Vec<u8> = Vec::new();
    for (k, v) in fields {
        body.extend(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n")
                .as_bytes(),
        );
    }
    body.extend(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend(bytes);
    body.extend(format!("\r\n--{boundary}--\r\n").as_bytes());
    let req = Request::builder()
        .method("POST")
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap();
    send(app, req).await
}

/// Creates a subject and returns its id.
pub async fn make_subject(app: &Router, token: &str, name: &str) -> String {
    let r = call(
        app,
        "POST",
        "/api/subjects",
        Some(token),
        Some(json!({"name": name})),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    r.body["id"].as_str().unwrap().to_string()
}

/// Creates a bank and returns its id.
pub async fn make_bank(app: &Router, token: &str, subject_id: &str, title: &str) -> String {
    let r = call(
        app,
        "POST",
        "/api/banks",
        Some(token),
        Some(json!({"subject_id": subject_id, "title": title})),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    r.body["id"].as_str().unwrap().to_string()
}

/// Inserts a single-choice question straight into the database (A is the answer).
pub async fn seed_question(
    pool: &PgPool,
    user_id: &str,
    bank_id: &str,
    chapter: Option<&str>,
    position: i32,
) -> uuid::Uuid {
    sqlx::query_scalar(
        "insert into questions (bank_id, user_id, chapter, question, choices, answer, position) \
         values ($1, $2, $3, $4, $5, $6, $7) returning id",
    )
    .bind(bank_id.parse::<uuid::Uuid>().unwrap())
    .bind(user_id.parse::<uuid::Uuid>().unwrap())
    .bind(chapter)
    .bind(format!("Question {position}"))
    .bind(json!(["A", "B"]))
    .bind(json!("A"))
    .bind(position)
    .fetch_one(pool)
    .await
    .unwrap()
}
