mod common;

use axum::Router;
use common::{app, call, make_bank, make_subject, register};
use serde_json::{Value, json};
use sqlx::PgPool;

fn msg(r: &common::Resp) -> &str {
    r.body["error"]["message"].as_str().unwrap_or("")
}

/// Ten Markdown blocks: "Đoạn 1" … "Đoạn 10".
fn ten_blocks() -> String {
    (1..=10)
        .map(|n| format!("Đoạn {n}"))
        .collect::<Vec<_>>()
        .join("\n\n")
}

async fn template_for(app: &Router, token: &str, public: bool) -> String {
    let sid = make_subject(app, token, "Toán").await;
    let bank = make_bank(app, token, &sid, "B").await;
    let r = call(
        app,
        "POST",
        &format!("/api/banks/{bank}/templates"),
        Some(token),
        Some(json!({"name": "Đề", "rules": [{"type": "default", "count": 1}]})),
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    let id = r.body["id"].as_str().unwrap().to_string();
    if public {
        let p = call(
            app,
            "PATCH",
            &format!("/api/templates/{id}"),
            Some(token),
            Some(json!({"is_public": true})),
        )
        .await;
        assert_eq!(p.status, 200);
    }
    id
}

async fn new_doc(app: &Router, token: &str, body: Value) -> common::Resp {
    call(app, "POST", "/api/documents", Some(token), Some(body)).await
}

#[sqlx::test(migrations = "./migrations")]
async fn create_with_an_attached_public_template(pool: PgPool) {
    let app = app(pool);
    let (author, _) = register(&app, "a@example.com").await;
    let (reader, _) = register(&app, "b@example.com").await;
    let tid = template_for(&app, &author, true).await;

    let r = new_doc(
        &app,
        &reader,
        json!({"title": "Ghi chú UML", "content_md": "# UML\n\nSơ đồ lớp…", "template_id": tid}),
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    let id = r.body["id"].as_str().unwrap();
    let got = call(
        &app,
        "GET",
        &format!("/api/documents/{id}"),
        Some(&reader),
        None,
    )
    .await;
    assert_eq!(got.status, 200);
    assert_eq!(got.body["content_md"], "# UML\n\nSơ đồ lớp…");
    assert_eq!(got.body["template"], json!({"id": tid, "name": "Đề"}));
    assert_eq!(got.body["is_public"], false);

    // other users cannot open it through the owner endpoint
    let denied = call(
        &app,
        "GET",
        &format!("/api/documents/{id}"),
        Some(&author),
        None,
    )
    .await;
    assert_eq!(denied.status, 404);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_private_template_of_someone_else_is_404(pool: PgPool) {
    let app = app(pool);
    let (author, _) = register(&app, "a@example.com").await;
    let (other, _) = register(&app, "b@example.com").await;
    let private = template_for(&app, &author, false).await;
    let r = new_doc(&app, &other, json!({"title": "T", "template_id": private})).await;
    assert_eq!(r.status, 404);
    // the owner may attach their own private template, and may later detach it
    let own = new_doc(&app, &author, json!({"title": "T", "template_id": private})).await;
    assert_eq!(own.status, 201, "{}", own.body);
    let id = own.body["id"].as_str().unwrap();
    let detach = call(
        &app,
        "PATCH",
        &format!("/api/documents/{id}"),
        Some(&author),
        Some(json!({"template_id": null})),
    )
    .await;
    assert_eq!(detach.status, 200);
    assert_eq!(detach.body["template"], Value::Null);
    let foreign = call(
        &app,
        "PATCH",
        &format!("/api/documents/{id}"),
        Some(&other),
        Some(json!({"title": "x"})),
    )
    .await;
    assert_eq!(foreign.status, 404);
}

#[sqlx::test(migrations = "./migrations")]
async fn titles_are_validated_and_own_list_is_newest_first(pool: PgPool) {
    let app = app(pool);
    let (t, _) = register(&app, "a@example.com").await;
    for bad in ["", "   ", &"x".repeat(201)] {
        let r = new_doc(&app, &t, json!({"title": bad})).await;
        assert_eq!(r.status, 400);
        assert_eq!(msg(&r), "Tiêu đề từ 1 đến 200 ký tự.");
    }
    let first = new_doc(&app, &t, json!({"title": "Cũ"})).await;
    let second = new_doc(&app, &t, json!({"title": "Mới"})).await;
    assert_eq!(first.body["content_md"], "");
    let list = call(&app, "GET", "/api/documents", Some(&t), None).await;
    let titles: Vec<&str> = list
        .body
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["Mới", "Cũ"]);
    assert!(
        list.body[0].get("content_md").is_none(),
        "the list does not carry bodies"
    );
    let id = second.body["id"].as_str().unwrap();
    let bad = call(
        &app,
        "PATCH",
        &format!("/api/documents/{id}"),
        Some(&t),
        Some(json!({"pricing": "gold"})),
    )
    .await;
    assert_eq!(bad.status, 400);
    let del = call(
        &app,
        "DELETE",
        &format!("/api/documents/{id}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(del.status, 204);
    assert_eq!(
        call(&app, "GET", "/api/documents", Some(&t), None)
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn gated_content_for_everyone_but_the_author(pool: PgPool) {
    let app = app(pool);
    let (author, _) = register(&app, "a@example.com").await;
    let (reader, _) = register(&app, "b@example.com").await;
    let r = new_doc(
        &app,
        &author,
        json!({"title": "Dài", "content_md": ten_blocks()}),
    )
    .await;
    let id = r.body["id"].as_str().unwrap().to_string();

    // not public yet: invisible to others
    assert_eq!(
        call(
            &app,
            "GET",
            &format!("/api/library/documents/{id}"),
            None,
            None
        )
        .await
        .status,
        404
    );
    let publish = call(
        &app,
        "PATCH",
        &format!("/api/documents/{id}"),
        Some(&author),
        Some(json!({"is_public": true, "pricing": "freemium"})),
    )
    .await;
    assert_eq!(publish.status, 200, "{}", publish.body);
    assert!(publish.body["published_at"].is_string());

    let anon = call(
        &app,
        "GET",
        &format!("/api/library/documents/{id}"),
        None,
        None,
    )
    .await;
    assert_eq!(anon.status, 200, "{}", anon.body);
    let content = anon.body["content_md"].as_str().unwrap();
    assert!(content.contains("Đoạn 5"));
    assert!(
        !content.contains("Đoạn 6"),
        "block 6 is absent from the response"
    );
    assert!(
        !String::from_utf8(anon.raw.clone())
            .unwrap()
            .contains("Đoạn 6")
    );
    assert_eq!(
        (
            anon.body["block_count"].clone(),
            anon.body["preview_blocks"].clone(),
            anon.body["entitled"].clone()
        ),
        (json!(10), json!(5), json!(false))
    );

    let signed_in = call(
        &app,
        "GET",
        &format!("/api/library/documents/{id}"),
        Some(&reader),
        None,
    )
    .await;
    assert_eq!(signed_in.body["content_md"], anon.body["content_md"]);

    let full = call(
        &app,
        "GET",
        &format!("/api/library/documents/{id}"),
        Some(&author),
        None,
    )
    .await;
    assert_eq!(full.body["content_md"], ten_blocks());
    assert_eq!(full.body["entitled"], true);

    // free documents are fully visible to everybody
    call(
        &app,
        "PATCH",
        &format!("/api/documents/{id}"),
        Some(&author),
        Some(json!({"pricing": "free"})),
    )
    .await;
    let free = call(
        &app,
        "GET",
        &format!("/api/library/documents/{id}"),
        None,
        None,
    )
    .await;
    assert_eq!(free.body["content_md"], ten_blocks());
}

#[sqlx::test(migrations = "./migrations")]
async fn library_list_search_and_unpublish(pool: PgPool) {
    let app = app(pool);
    let (author, _) = register(&app, "a@example.com").await;
    assert_eq!(
        call(&app, "GET", "/api/library/documents", None, None)
            .await
            .body,
        json!([])
    );
    let mut ids = vec![];
    for title in ["Ghi chú UML", "Ôn thi Nihongo"] {
        let r = new_doc(
            &app,
            &author,
            json!({"title": title, "content_md": "a\n\nb"}),
        )
        .await;
        let id = r.body["id"].as_str().unwrap().to_string();
        call(
            &app,
            "PATCH",
            &format!("/api/documents/{id}"),
            Some(&author),
            Some(json!({"is_public": true})),
        )
        .await;
        ids.push(id);
    }
    let all = call(&app, "GET", "/api/library/documents", None, None).await;
    let titles: Vec<&str> = all
        .body
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["title"].as_str().unwrap())
        .collect();
    assert_eq!(
        titles,
        ["Ôn thi Nihongo", "Ghi chú UML"],
        "newest published first"
    );
    assert_eq!(all.body[0]["author_name"], "a");
    assert_eq!(all.body[0]["block_count"], 2);

    let found = call(&app, "GET", "/api/library/documents?q=uml", None, None).await;
    assert_eq!(found.body.as_array().unwrap().len(), 1);
    assert_eq!(found.body[0]["title"], "Ghi chú UML");

    call(
        &app,
        "PATCH",
        &format!("/api/documents/{}", ids[0]),
        Some(&author),
        Some(json!({"is_public": false})),
    )
    .await;
    assert_eq!(
        call(&app, "GET", "/api/library/documents", None, None)
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn library_documents_carry_school_and_the_attached_templates_subject(pool: PgPool) {
    let app = app(pool);
    let (author, _) = register(&app, "a@example.com").await;
    let tid = template_for(&app, &author, false).await;
    let r = new_doc(
        &app,
        &author,
        json!({"title": "Tài liệu", "content_md": "a\n\nb", "template_id": tid}),
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    let id = r.body["id"].as_str().unwrap().to_string();
    let uri = format!("/api/documents/{id}");

    let published = call(
        &app,
        "PATCH",
        &uri,
        Some(&author),
        Some(json!({"is_public": true, "school": " ĐH Bách Khoa "})),
    )
    .await;
    assert_eq!(published.status, 200, "{}", published.body);
    assert_eq!(published.body["school"], "ĐH Bách Khoa");

    let list = call(&app, "GET", "/api/library/documents", None, None).await;
    assert_eq!(list.body[0]["school"], "ĐH Bách Khoa");
    assert_eq!(list.body[0]["subject_name"], "Toán");
    let one = call(
        &app,
        "GET",
        &format!("/api/library/documents/{id}"),
        None,
        None,
    )
    .await;
    assert_eq!(one.body["school"], "ĐH Bách Khoa");
    assert_eq!(one.body["subject_name"], "Toán");
    let found = call(&app, "GET", "/api/library/documents?q=khoa", None, None).await;
    assert_eq!(found.body.as_array().unwrap().len(), 1);

    let long = call(
        &app,
        "PATCH",
        &uri,
        Some(&author),
        Some(json!({"school": "x".repeat(101)})),
    )
    .await;
    assert_eq!(long.status, 400, "{}", long.body);
    let cleared = call(
        &app,
        "PATCH",
        &uri,
        Some(&author),
        Some(json!({"school": null})),
    )
    .await;
    assert_eq!(cleared.body["school"], Value::Null);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_document_with_unlocks_cannot_be_deleted(pool: PgPool) {
    let app = app(pool.clone());
    let (author, _) = register(&app, "a@example.com").await;
    let (reader, reader_id) = register(&app, "b@example.com").await;
    let r = new_doc(
        &app,
        &author,
        json!({"title": "Trả phí", "content_md": "a\n\nb"}),
    )
    .await;
    let id = r.body["id"].as_str().unwrap().to_string();
    sqlx::query(
        "insert into template_unlocks (user_id, item_type, item_id) values ($1, 'document', $2)",
    )
    .bind(reader_id.parse::<uuid::Uuid>().unwrap())
    .bind(id.parse::<uuid::Uuid>().unwrap())
    .execute(&pool)
    .await
    .unwrap();
    let del = call(
        &app,
        "DELETE",
        &format!("/api/documents/{id}"),
        Some(&author),
        None,
    )
    .await;
    assert_eq!(del.status, 409);
    assert_eq!(msg(&del), "Không thể xóa tài liệu đã có người mở khóa.");
    // the reader is irrelevant to ownership
    assert_eq!(
        call(
            &app,
            "DELETE",
            &format!("/api/documents/{id}"),
            Some(&reader),
            None
        )
        .await
        .status,
        404
    );
}
