mod common;

use axum::Router;
use common::{app, call, make_bank, make_subject, register, seed_question};
use serde_json::{Value, json};
use sqlx::PgPool;

struct Author {
    app: Router,
    token: String,
    bank_id: String,
}

async fn setup(pool: &PgPool, questions: i32, subject: &str, bank: &str) -> Author {
    let app = app(pool.clone());
    let (token, user_id) = register(&app, "author@example.com").await;
    let sid = make_subject(&app, &token, subject).await;
    let bank_id = make_bank(&app, &token, &sid, bank).await;
    for n in 1..=questions {
        seed_question(pool, &user_id, &bank_id, None, n).await;
    }
    Author {
        app,
        token,
        bank_id,
    }
}

impl Author {
    async fn template(&self, name: &str) -> String {
        let r = call(
            &self.app,
            "POST",
            &format!("/api/banks/{}/templates", self.bank_id),
            Some(&self.token),
            Some(
                json!({"name": name, "rules": [{"type": "default", "count": 100}],
                        "shuffle_questions": false}),
            ),
        )
        .await;
        assert_eq!(r.status, 201, "{}", r.body);
        r.body["id"].as_str().unwrap().to_string()
    }

    async fn publish(&self, id: &str, body: Value) -> common::Resp {
        call(
            &self.app,
            "PATCH",
            &format!("/api/templates/{id}"),
            Some(&self.token),
            Some(body),
        )
        .await
    }
}

async fn get(app: &Router, uri: &str, token: Option<&str>) -> common::Resp {
    call(app, "GET", uri, token, None).await
}

#[sqlx::test(migrations = "./migrations")]
async fn school_tag_is_trimmed_listed_searchable_and_clearable(pool: PgPool) {
    let a = setup(&pool, 2, "Toán", "Ngân hàng").await;
    let id = a.template("Đề 1").await;

    let set = a
        .publish(
            &id,
            json!({"is_public": true, "school": "  ĐH Bách Khoa  "}),
        )
        .await;
    assert_eq!(set.status, 200, "{}", set.body);
    assert_eq!(set.body["school"], "ĐH Bách Khoa");

    let list = get(&a.app, "/api/library/templates", None).await;
    assert_eq!(list.body[0]["school"], "ĐH Bách Khoa");
    let found = get(&a.app, "/api/library/templates?q=b%C3%A1ch", None).await;
    assert_eq!(found.body.as_array().unwrap().len(), 1);

    // omitted keeps it; too long is rejected; null clears it
    let keep = a.publish(&id, json!({"pricing": "free"})).await;
    assert_eq!(keep.body["school"], "ĐH Bách Khoa");
    let long = a.publish(&id, json!({"school": "x".repeat(101)})).await;
    assert_eq!(long.status, 400, "{}", long.body);
    let cleared = a.publish(&id, json!({"school": null})).await;
    assert_eq!(cleared.body["school"], Value::Null);
}

#[sqlx::test(migrations = "./migrations")]
async fn publish_lists_and_unpublish_hides(pool: PgPool) {
    let a = setup(&pool, 4, "Toán", "Ngân hàng").await;
    let id = a.template("Đề 1").await;

    // private templates are not listed and 404 for anonymous visitors
    assert_eq!(
        get(&a.app, "/api/library/templates", None).await.body,
        json!([])
    );
    assert_eq!(
        get(&a.app, &format!("/api/library/templates/{id}"), None)
            .await
            .status,
        404
    );

    let published = a
        .publish(&id, json!({"is_public": true, "pricing": "free"}))
        .await;
    assert_eq!(published.status, 200, "{}", published.body);
    let list = get(&a.app, "/api/library/templates", None).await;
    let rows = list.body.as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert!(rows[0]["published_at"].is_string());
    assert_eq!(rows[0]["name"], "Đề 1");
    assert_eq!(rows[0]["author_name"], "author");
    assert_eq!(rows[0]["subject_name"], "Toán");
    assert_eq!(rows[0]["bank_title"], "Ngân hàng");
    assert_eq!(
        (rows[0]["pool_count"].clone(), rows[0]["entitled"].clone()),
        (json!(4), json!(true))
    );

    a.publish(&id, json!({"is_public": false})).await;
    assert_eq!(
        get(&a.app, "/api/library/templates", None).await.body,
        json!([])
    );
    let (other, _) = register(&a.app, "other@example.com").await;
    assert_eq!(
        get(&a.app, &format!("/api/library/templates/{id}"), None)
            .await
            .status,
        404
    );
    assert_eq!(
        get(
            &a.app,
            &format!("/api/library/templates/{id}"),
            Some(&other)
        )
        .await
        .status,
        404
    );
    // the author still reads it
    assert_eq!(
        get(
            &a.app,
            &format!("/api/library/templates/{id}"),
            Some(&a.token)
        )
        .await
        .status,
        200
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn search_matches_name_bank_and_subject_ignoring_case(pool: PgPool) {
    let a = setup(&pool, 1, "ITSS", "UML Trắc nghiệm").await;
    let uml = a.template("Kiểm tra giữa kỳ").await;
    let other = a.template("Đề khác").await;
    for id in [&uml, &other] {
        a.publish(id, json!({"is_public": true})).await;
    }
    let by_bank = get(&a.app, "/api/library/templates?q=uml", None).await;
    assert_eq!(
        by_bank.body.as_array().unwrap().len(),
        2,
        "both templates share the bank"
    );
    let by_name = get(&a.app, "/api/library/templates?q=GIỮA", None).await;
    assert_eq!(by_name.body.as_array().unwrap().len(), 1);
    let by_subject = get(&a.app, "/api/library/templates?q=itss", None).await;
    assert_eq!(by_subject.body.as_array().unwrap().len(), 2);
    assert_eq!(
        get(&a.app, "/api/library/templates?q=zzz", None).await.body,
        json!([])
    );
    // LIKE wildcards in the search are literal
    assert_eq!(
        get(&a.app, "/api/library/templates?q=%25", None).await.body,
        json!([])
    );
    // a blank query lists everything
    assert_eq!(
        get(&a.app, "/api/library/templates?q=", None)
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn detail_never_contains_answers(pool: PgPool) {
    let a = setup(&pool, 3, "Toán", "B").await;
    let id = a.template("Đề").await;
    a.publish(&id, json!({"is_public": true, "pricing": "free"}))
        .await;
    for token in [Some(a.token.as_str()), None] {
        let r = get(&a.app, &format!("/api/library/templates/{id}"), token).await;
        assert_eq!(r.status, 200, "{}", r.body);
        let questions = r.body["questions"].as_array().unwrap();
        assert_eq!(questions.len(), 3);
        for q in questions {
            let obj = q.as_object().unwrap();
            assert!(!obj.contains_key("answer"), "{q}");
            assert!(!obj.contains_key("explanation"), "{q}");
            assert!(obj.contains_key("question") && obj.contains_key("choices"));
        }
        let raw = String::from_utf8(r.raw).unwrap();
        assert!(!raw.contains("\"answer\""));
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn freemium_detail_is_cut_to_the_preview_for_everyone_but_the_author(pool: PgPool) {
    let a = setup(&pool, 7, "Toán", "B").await;
    let id = a.template("Đề").await;
    a.publish(&id, json!({"is_public": true, "pricing": "freemium"}))
        .await;
    let (other, _) = register(&a.app, "other@example.com").await;

    let anon = get(&a.app, &format!("/api/library/templates/{id}"), None).await;
    assert_eq!(
        anon.body["questions"].as_array().unwrap().len(),
        4,
        "ceil(7 / 2)"
    );
    assert_eq!(
        (
            anon.body["pool_count"].clone(),
            anon.body["preview_count"].clone(),
            anon.body["entitled"].clone()
        ),
        (json!(7), json!(4), json!(false))
    );
    let signed_in = get(
        &a.app,
        &format!("/api/library/templates/{id}"),
        Some(&other),
    )
    .await;
    assert_eq!(signed_in.body["questions"], anon.body["questions"]);

    let author = get(
        &a.app,
        &format!("/api/library/templates/{id}"),
        Some(&a.token),
    )
    .await;
    assert_eq!(author.body["questions"].as_array().unwrap().len(), 7);
    assert_eq!(author.body["entitled"], true);
}

#[sqlx::test(migrations = "./migrations")]
async fn invalid_pricing_is_rejected(pool: PgPool) {
    let a = setup(&pool, 1, "Toán", "B").await;
    let id = a.template("Đề").await;
    let r = a.publish(&id, json!({"pricing": "gold"})).await;
    assert_eq!(r.status, 400, "{}", r.body);
}
