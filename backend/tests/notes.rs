mod common;

use common::{app, call, register};
use serde_json::json;
use sqlx::PgPool;

fn msg(r: &common::Resp) -> &str {
    r.body["error"]["message"].as_str().unwrap_or("")
}

#[sqlx::test(migrations = "./migrations")]
async fn create_then_replace_keeps_one_note(pool: PgPool) {
    let app = app(pool);
    let (t, _) = register(&app, "a@example.com").await;
    let id = uuid::Uuid::new_v4();
    let url = format!("/api/notes/question/{id}");

    let first = call(
        &app,
        "PUT",
        &url,
        Some(&t),
        Some(json!({"content": "  Tính sẵn sàng = hệ thống dùng được khi cần "})),
    )
    .await;
    assert_eq!(first.status, 200, "{}", first.body);
    assert_eq!(
        first.body["content"],
        "Tính sẵn sàng = hệ thống dùng được khi cần"
    );

    let second = call(
        &app,
        "PUT",
        &url,
        Some(&t),
        Some(json!({"content": "Bản mới"})),
    )
    .await;
    assert_eq!(second.body["content"], "Bản mới");

    let list = call(
        &app,
        "GET",
        &format!("/api/notes?target_type=question&target_ids={id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(list.status, 200);
    let rows = list.body.as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["content"], "Bản mới");
    assert_eq!(rows[0]["target_id"], id.to_string());
}

#[sqlx::test(migrations = "./migrations")]
async fn blank_content_deletes(pool: PgPool) {
    let app = app(pool);
    let (t, _) = register(&app, "a@example.com").await;
    let id = uuid::Uuid::new_v4();
    let url = format!("/api/notes/card/{id}");
    call(&app, "PUT", &url, Some(&t), Some(json!({"content": "x"}))).await;
    let del = call(&app, "PUT", &url, Some(&t), Some(json!({"content": "   "}))).await;
    assert_eq!(del.status, 204);
    let list = call(
        &app,
        "GET",
        &format!("/api/notes?target_type=card&target_ids={id}"),
        Some(&t),
        None,
    )
    .await;
    assert!(list.body.as_array().unwrap().is_empty());
    // deleting a note that does not exist is still a quiet 204
    let again = call(&app, "PUT", &url, Some(&t), Some(json!({"content": ""}))).await;
    assert_eq!(again.status, 204);
}

#[sqlx::test(migrations = "./migrations")]
async fn notes_are_private(pool: PgPool) {
    let app = app(pool);
    let (a, _) = register(&app, "a@example.com").await;
    let (b, _) = register(&app, "b@example.com").await;
    let id = uuid::Uuid::new_v4();
    call(
        &app,
        "PUT",
        &format!("/api/notes/question/{id}"),
        Some(&a),
        Some(json!({"content": "của A"})),
    )
    .await;
    let theirs = call(
        &app,
        "GET",
        &format!("/api/notes?target_type=question&target_ids={id}"),
        Some(&b),
        None,
    )
    .await;
    assert!(theirs.body.as_array().unwrap().is_empty());
    // B writing the same target does not touch A's note
    call(
        &app,
        "PUT",
        &format!("/api/notes/question/{id}"),
        Some(&b),
        Some(json!({"content": "của B"})),
    )
    .await;
    let mine = call(
        &app,
        "GET",
        "/api/notes?target_type=question",
        Some(&a),
        None,
    )
    .await;
    assert_eq!(mine.body[0]["content"], "của A");
    let anon = call(&app, "GET", "/api/notes", None, None).await;
    assert_eq!(anon.status, 401);
}

#[sqlx::test(migrations = "./migrations")]
async fn validation(pool: PgPool) {
    let app = app(pool);
    let (t, _) = register(&app, "a@example.com").await;
    let id = uuid::Uuid::new_v4();

    let bad_type = call(
        &app,
        "PUT",
        &format!("/api/notes/deck/{id}"),
        Some(&t),
        Some(json!({"content": "x"})),
    )
    .await;
    assert_eq!(bad_type.status, 400);

    let max = "ă".repeat(4000);
    let ok = call(
        &app,
        "PUT",
        &format!("/api/notes/question/{id}"),
        Some(&t),
        Some(json!({"content": max})),
    )
    .await;
    assert_eq!(ok.status, 200, "4,000 characters is allowed");
    let long = "ă".repeat(4001);
    let too_long = call(
        &app,
        "PUT",
        &format!("/api/notes/question/{id}"),
        Some(&t),
        Some(json!({"content": long})),
    )
    .await;
    assert_eq!(too_long.status, 400);
    assert_eq!(msg(&too_long), "Ghi chú tối đa 4.000 ký tự.");

    let bad_ids = call(&app, "GET", "/api/notes?target_ids=abc", Some(&t), None).await;
    assert_eq!(bad_ids.status, 400);
    let bad_list_type = call(&app, "GET", "/api/notes?target_type=deck", Some(&t), None).await;
    assert_eq!(bad_list_type.status, 400);

    // several ids at once
    let other = uuid::Uuid::new_v4();
    call(
        &app,
        "PUT",
        &format!("/api/notes/question/{other}"),
        Some(&t),
        Some(json!({"content": "hai"})),
    )
    .await;
    let both = call(
        &app,
        "GET",
        &format!("/api/notes?target_type=question&target_ids={id},{other}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(both.body.as_array().unwrap().len(), 2);
}
