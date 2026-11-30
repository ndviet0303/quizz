mod common;

use common::{app, call, make_bank, make_subject, register, seed_question};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

#[sqlx::test(migrations = "./migrations")]
async fn create_and_read_bank(pool: PgPool) {
    let app = app(pool);
    let (t, _) = register(&app, "a@example.com").await;
    let sid = make_subject(&app, &t, "Toán").await;
    let bid = make_bank(&app, &t, &sid, "Đề thi thử 01").await;
    let r = call(&app, "GET", &format!("/api/banks/{bid}"), Some(&t), None).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.body["title"], "Đề thi thử 01");
    assert_eq!(r.body["version"], "1.0");
    assert_eq!(r.body["subject_name"], "Toán");
    assert_eq!(r.body["questions"], json!([]));
    assert_eq!(r.body["templates"], json!([]));
}

#[sqlx::test(migrations = "./migrations")]
async fn foreign_bank_is_404(pool: PgPool) {
    let app = app(pool);
    let (a, _) = register(&app, "a@example.com").await;
    let (b, _) = register(&app, "b@example.com").await;
    let sid = make_subject(&app, &a, "Toán").await;
    let bid = make_bank(&app, &a, &sid, "Của A").await;
    for (m, body) in [
        ("GET", None),
        ("PATCH", Some(json!({"title": "x"}))),
        ("DELETE", None),
    ] {
        let r = call(&app, m, &format!("/api/banks/{bid}"), Some(&b), body).await;
        assert_eq!(r.status, 404, "{m}");
    }
    // and the owner can still see it
    assert_eq!(
        call(&app, "GET", &format!("/api/banks/{bid}"), Some(&a), None)
            .await
            .status,
        200
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn bank_in_foreign_subject_is_404(pool: PgPool) {
    let app = app(pool);
    let (a, _) = register(&app, "a@example.com").await;
    let (b, _) = register(&app, "b@example.com").await;
    let sid = make_subject(&app, &a, "Toán").await;
    let r = call(
        &app,
        "POST",
        "/api/banks",
        Some(&b),
        Some(json!({"subject_id": sid, "title": "x"})),
    )
    .await;
    assert_eq!(r.status, 404);
}

#[sqlx::test(migrations = "./migrations")]
async fn list_has_counts_and_subject_filter(pool: PgPool) {
    let app = app(pool.clone());
    let (t, uid) = register(&app, "a@example.com").await;
    let s1 = make_subject(&app, &t, "Một").await;
    let s2 = make_subject(&app, &t, "Hai").await;
    let b1 = make_bank(&app, &t, &s1, "B1").await;
    make_bank(&app, &t, &s2, "B2").await;
    seed_question(&pool, &uid, &b1, None, 1).await;
    seed_question(&pool, &uid, &b1, None, 2).await;
    call(
        &app,
        "POST",
        &format!("/api/banks/{b1}/templates"),
        Some(&t),
        Some(json!({"name": "T", "rules": [{"type": "all", "count": 5}]})),
    )
    .await;

    let all = call(&app, "GET", "/api/banks", Some(&t), None).await;
    assert_eq!(all.body.as_array().unwrap().len(), 2);
    let only = call(
        &app,
        "GET",
        &format!("/api/banks?subject_id={s1}"),
        Some(&t),
        None,
    )
    .await;
    let rows = only.body.as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["question_count"], 2);
    assert_eq!(rows[0]["template_count"], 1);

    let subjects = call(&app, "GET", "/api/subjects", Some(&t), None).await;
    assert_eq!(subjects.body[0]["bank_count"], 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn deleting_a_subject_removes_its_banks(pool: PgPool) {
    let app = app(pool);
    let (t, _) = register(&app, "a@example.com").await;
    let sid = make_subject(&app, &t, "Toán").await;
    let b1 = make_bank(&app, &t, &sid, "B1").await;
    make_bank(&app, &t, &sid, "B2").await;
    assert_eq!(
        call(
            &app,
            "DELETE",
            &format!("/api/subjects/{sid}"),
            Some(&t),
            None
        )
        .await
        .status,
        204
    );
    // the subject is gone, so the filtered list answers 404
    assert_eq!(
        call(
            &app,
            "GET",
            &format!("/api/banks?subject_id={sid}"),
            Some(&t),
            None
        )
        .await
        .status,
        404
    );
    assert_eq!(
        call(&app, "GET", &format!("/api/banks/{b1}"), Some(&t), None)
            .await
            .status,
        404
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn patch_bank_fields(pool: PgPool) {
    let app = app(pool);
    let (t, _) = register(&app, "a@example.com").await;
    let sid = make_subject(&app, &t, "Toán").await;
    let bid = make_bank(&app, &t, &sid, "Cũ").await;
    let r = call(
        &app,
        "PATCH",
        &format!("/api/banks/{bid}"),
        Some(&t),
        Some(json!({"title": "Mới", "version": "2.0", "author": "An", "description": "Mô tả"})),
    )
    .await;
    assert_eq!(r.status, 200);
    assert_eq!(r.body["title"], "Mới");
    assert_eq!(r.body["version"], "2.0");
    assert_eq!(r.body["author"], "An");
    let bad = call(
        &app,
        "PATCH",
        &format!("/api/banks/{bid}"),
        Some(&t),
        Some(json!({"title": "  "})),
    )
    .await;
    assert_eq!(bad.status, 400);
    assert_eq!(
        call(&app, "DELETE", &format!("/api/banks/{bid}"), Some(&t), None)
            .await
            .status,
        204
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn template_with_chapter_rule_has_pool_count(pool: PgPool) {
    let app = app(pool.clone());
    let (t, uid) = register(&app, "a@example.com").await;
    let sid = make_subject(&app, &t, "Toán").await;
    let bid = make_bank(&app, &t, &sid, "B").await;
    for i in 1..=4 {
        seed_question(&pool, &uid, &bid, Some("Chương 1"), i).await;
    }
    seed_question(&pool, &uid, &bid, Some("Chương 2"), 5).await;
    let r = call(&app, "POST", &format!("/api/banks/{bid}/templates"), Some(&t),
        Some(json!({"name": "Chương 1", "rules": [{"type": "default", "count": 10, "chapter": "Chương 1"}]}))).await;
    assert_eq!(r.status, 201);
    assert_eq!(r.body["pool_count"], 4);
    assert_eq!(r.body["mode"], "practice");
    assert_eq!(r.body["shuffle_questions"], true);
    assert_eq!(r.body["is_public"], false);
    assert_eq!(r.body["pricing"], "free");
    // the bank detail carries the same pool_count
    let detail = call(&app, "GET", &format!("/api/banks/{bid}"), Some(&t), None).await;
    assert_eq!(detail.body["templates"][0]["pool_count"], 4);
}

#[sqlx::test(migrations = "./migrations")]
async fn template_validation(pool: PgPool) {
    let app = app(pool);
    let (t, _) = register(&app, "a@example.com").await;
    let sid = make_subject(&app, &t, "Toán").await;
    let bid = make_bank(&app, &t, &sid, "B").await;
    let uri = format!("/api/banks/{bid}/templates");

    let no_rules = call(
        &app,
        "POST",
        &uri,
        Some(&t),
        Some(json!({"name": "T", "rules": []})),
    )
    .await;
    assert_eq!(no_rules.status, 400);
    assert_eq!(
        no_rules.body["error"]["message"],
        "Cần ít nhất một quy tắc lấy câu hỏi."
    );

    let rule = json!([{"type": "all", "count": 1}]);
    for body in [
        json!({"name": "T", "mode": "weird", "rules": rule}),
        json!({"name": "T", "time_limit_seconds": 0, "rules": rule}),
        json!({"name": "", "rules": rule}),
        json!({"name": "T", "rules": [{"type": "all", "count": 0}]}),
    ] {
        assert_eq!(
            call(&app, "POST", &uri, Some(&t), Some(body.clone()))
                .await
                .status,
            400,
            "{body}"
        );
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn template_patch_publish_and_delete(pool: PgPool) {
    let app = app(pool);
    let (a, _) = register(&app, "a@example.com").await;
    let (b, _) = register(&app, "b@example.com").await;
    let sid = make_subject(&app, &a, "Toán").await;
    let bid = make_bank(&app, &a, &sid, "B").await;
    let created = call(
        &app,
        "POST",
        &format!("/api/banks/{bid}/templates"),
        Some(&a),
        Some(
            json!({"name": "T", "time_limit_seconds": 600, "rules": [{"type": "all", "count": 3}]}),
        ),
    )
    .await;
    let tid = created.body["id"].as_str().unwrap().to_string();
    let uri = format!("/api/templates/{tid}");

    let published = call(
        &app,
        "PATCH",
        &uri,
        Some(&a),
        Some(json!({"is_public": true, "pricing": "freemium"})),
    )
    .await;
    assert_eq!(published.status, 200);
    assert_eq!(published.body["is_public"], true);
    assert_eq!(published.body["pricing"], "freemium");
    assert!(published.body["published_at"].is_string());
    assert_eq!(published.body["time_limit_seconds"], 600);

    let cleared = call(
        &app,
        "PATCH",
        &uri,
        Some(&a),
        Some(json!({"time_limit_seconds": null})),
    )
    .await;
    assert!(cleared.body["time_limit_seconds"].is_null());
    assert_eq!(cleared.body["is_public"], true);

    let bad = call(
        &app,
        "PATCH",
        &uri,
        Some(&a),
        Some(json!({"pricing": "paid"})),
    )
    .await;
    assert_eq!(bad.status, 400);

    assert_eq!(
        call(&app, "PATCH", &uri, Some(&b), Some(json!({"name": "x"})))
            .await
            .status,
        404
    );
    assert_eq!(call(&app, "DELETE", &uri, Some(&b), None).await.status, 404);
    assert_eq!(call(&app, "DELETE", &uri, Some(&a), None).await.status, 204);
}

#[sqlx::test(migrations = "./migrations")]
async fn template_with_unlocks_cannot_be_deleted(pool: PgPool) {
    let app = app(pool.clone());
    let (a, _) = register(&app, "a@example.com").await;
    let (_, buyer) = register(&app, "b@example.com").await;
    let sid = make_subject(&app, &a, "Toán").await;
    let bid = make_bank(&app, &a, &sid, "B").await;
    let created = call(
        &app,
        "POST",
        &format!("/api/banks/{bid}/templates"),
        Some(&a),
        Some(json!({"name": "T", "rules": [{"type": "all", "count": 3}]})),
    )
    .await;
    let tid = created.body["id"].as_str().unwrap().to_string();
    sqlx::query(
        "insert into template_unlocks (user_id, item_type, item_id) values ($1, 'template', $2)",
    )
    .bind(buyer.parse::<Uuid>().unwrap())
    .bind(tid.parse::<Uuid>().unwrap())
    .execute(&pool)
    .await
    .unwrap();
    let r = call(
        &app,
        "DELETE",
        &format!("/api/templates/{tid}"),
        Some(&a),
        None,
    )
    .await;
    assert_eq!(r.status, 409);
    assert_eq!(
        r.body["error"]["message"],
        "Không thể xóa mẫu đề đã có người mở khóa. Hãy chuyển mẫu đề về riêng tư."
    );
}
