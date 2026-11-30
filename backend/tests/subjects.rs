mod common;

use common::{app, call, register};
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrations = "./migrations")]
async fn create_subject_returns_slug_and_zero_banks(pool: PgPool) {
    let app = app(pool);
    let (t, _) = register(&app, "a@example.com").await;
    let r = call(
        &app,
        "POST",
        "/api/subjects",
        Some(&t),
        Some(json!({"name": "Tiếng Nhật"})),
    )
    .await;
    assert_eq!(r.status, 201);
    assert_eq!(r.body["slug"], "tiếng-nhật");
    assert_eq!(r.body["bank_count"], 0);
    let list = call(&app, "GET", "/api/subjects", Some(&t), None).await;
    assert_eq!(list.body.as_array().unwrap().len(), 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn duplicate_slug_is_409(pool: PgPool) {
    let app = app(pool);
    let (t, _) = register(&app, "a@example.com").await;
    call(
        &app,
        "POST",
        "/api/subjects",
        Some(&t),
        Some(json!({"name": "Toán"})),
    )
    .await;
    let r = call(
        &app,
        "POST",
        "/api/subjects",
        Some(&t),
        Some(json!({"name": " toán "})),
    )
    .await;
    assert_eq!(r.status, 409);
    assert_eq!(r.body["error"]["message"], "Môn học này đã tồn tại.");
    // another user may reuse the name
    let (t2, _) = register(&app, "b@example.com").await;
    let ok = call(
        &app,
        "POST",
        "/api/subjects",
        Some(&t2),
        Some(json!({"name": "Toán"})),
    )
    .await;
    assert_eq!(ok.status, 201);
}

#[sqlx::test(migrations = "./migrations")]
async fn name_length_is_validated(pool: PgPool) {
    let app = app(pool);
    let (t, _) = register(&app, "a@example.com").await;
    for name in ["", "   ", &"x".repeat(121)] {
        let r = call(
            &app,
            "POST",
            "/api/subjects",
            Some(&t),
            Some(json!({"name": name})),
        )
        .await;
        assert_eq!(r.status, 400, "{name:?}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn rename_and_ownership(pool: PgPool) {
    let app = app(pool);
    let (a, _) = register(&app, "a@example.com").await;
    let (b, _) = register(&app, "b@example.com").await;
    let created = call(
        &app,
        "POST",
        "/api/subjects",
        Some(&a),
        Some(json!({"name": "Cũ"})),
    )
    .await;
    let id = created.body["id"].as_str().unwrap().to_string();

    let r = call(
        &app,
        "PATCH",
        &format!("/api/subjects/{id}"),
        Some(&a),
        Some(json!({"name": "Mới"})),
    )
    .await;
    assert_eq!(r.status, 200);
    assert_eq!(r.body["name"], "Mới");
    assert_eq!(r.body["slug"], "mới");

    let foreign = call(
        &app,
        "PATCH",
        &format!("/api/subjects/{id}"),
        Some(&b),
        Some(json!({"name": "X"})),
    )
    .await;
    assert_eq!(foreign.status, 404);
    let foreign_del = call(
        &app,
        "DELETE",
        &format!("/api/subjects/{id}"),
        Some(&b),
        None,
    )
    .await;
    assert_eq!(foreign_del.status, 404);
    assert_eq!(
        call(&app, "GET", "/api/subjects", None, None).await.status,
        401
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn delete_removes_the_subject(pool: PgPool) {
    let app = app(pool);
    let (t, _) = register(&app, "a@example.com").await;
    let created = call(
        &app,
        "POST",
        "/api/subjects",
        Some(&t),
        Some(json!({"name": "Hóa"})),
    )
    .await;
    let id = created.body["id"].as_str().unwrap();
    let del = call(
        &app,
        "DELETE",
        &format!("/api/subjects/{id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(del.status, 204);
    let list = call(&app, "GET", "/api/subjects", Some(&t), None).await;
    assert!(list.body.as_array().unwrap().is_empty());
}
