mod common;

use axum::Router;
use common::{app, call, make_bank, make_subject, register};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn setup(pool: PgPool) -> (Router, String, String) {
    let app = app(pool);
    let (t, _) = register(&app, "a@example.com").await;
    let sid = make_subject(&app, &t, "Toán").await;
    let bid = make_bank(&app, &t, &sid, "B").await;
    (app, t, bid)
}

async fn post_q(app: &Router, t: &str, bid: &str, body: Value) -> common::Resp {
    call(
        app,
        "POST",
        &format!("/api/banks/{bid}/questions"),
        Some(t),
        Some(body),
    )
    .await
}

fn msg(r: &common::Resp) -> &str {
    r.body["error"]["message"].as_str().unwrap_or("")
}

#[sqlx::test(migrations = "./migrations")]
async fn single_choice_gets_next_position(pool: PgPool) {
    let (app, t, bid) = setup(pool).await;
    let q = json!({"question_type": "single", "question": "2+2?", "choices": ["3", "4"], "answer": "4"});
    let first = post_q(&app, &t, &bid, q.clone()).await;
    assert_eq!(first.status, 201);
    assert_eq!(first.body["position"], 1);
    assert_eq!(first.body["type"], "default");
    assert_eq!(first.body["difficulty"], "1");
    let second = post_q(&app, &t, &bid, q).await;
    assert_eq!(second.body["position"], 2);
}

#[sqlx::test(migrations = "./migrations")]
async fn single_answer_must_be_a_choice(pool: PgPool) {
    let (app, t, bid) = setup(pool).await;
    let r = post_q(
        &app,
        &t,
        &bid,
        json!({"question_type": "single", "question": "q", "choices": ["a", "b"], "answer": "c"}),
    )
    .await;
    assert_eq!(r.status, 400);
    assert_eq!(msg(&r), "Đáp án đúng phải nằm trong danh sách lựa chọn.");
}

#[sqlx::test(migrations = "./migrations")]
async fn multiple_choice_keeps_array_answer(pool: PgPool) {
    let (app, t, bid) = setup(pool).await;
    let r = post_q(&app, &t, &bid, json!({"question_type": "multiple", "question": "q", "choices": ["a", "b", "c"], "answer": ["a", "c"]})).await;
    assert_eq!(r.status, 201);
    assert_eq!(r.body["answer"], json!(["a", "c"]));
    let bad = post_q(&app, &t, &bid, json!({"question_type": "multiple", "question": "q", "choices": ["a", "b"], "answer": ["a", "z"]})).await;
    assert_eq!(bad.status, 400);
    let empty = post_q(
        &app,
        &t,
        &bid,
        json!({"question_type": "multiple", "question": "q", "choices": ["a", "b"], "answer": []}),
    )
    .await;
    assert_eq!(empty.status, 400);
}

#[sqlx::test(migrations = "./migrations")]
async fn fill_in_blank_with_variants_has_null_choices(pool: PgPool) {
    let (app, t, bid) = setup(pool).await;
    let r = post_q(&app, &t, &bid, json!({"question_type": "fill_in_blank", "question": "Thủ đô của Việt Nam?", "answer": ["Hà Nội", "Ha Noi"], "choices": ["ignored", "x"]})).await;
    assert_eq!(r.status, 201);
    assert!(r.body["choices"].is_null());
    assert_eq!(r.body["answer"], json!(["Hà Nội", "Ha Noi"]));
    let blank = post_q(
        &app,
        &t,
        &bid,
        json!({"question_type": "fill_in_blank", "question": "q", "answer": "  "}),
    )
    .await;
    assert_eq!(blank.status, 400);
}

#[sqlx::test(migrations = "./migrations")]
async fn too_few_choices(pool: PgPool) {
    let (app, t, bid) = setup(pool).await;
    for ty in ["single", "multiple"] {
        let r = post_q(
            &app,
            &t,
            &bid,
            json!({"question_type": ty, "question": "q", "choices": ["only"], "answer": "only"}),
        )
        .await;
        assert_eq!(r.status, 400, "{ty}");
        assert_eq!(msg(&r), "Vui lòng nhập ít nhất hai lựa chọn.");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn invalid_image_url_and_empty_question(pool: PgPool) {
    let (app, t, bid) = setup(pool).await;
    for url in ["//evil.example/x.png", "ftp://x"] {
        let r = post_q(&app, &t, &bid, json!({"question_type": "single", "question": "q", "choices": ["a", "b"], "answer": "a", "image_url": url})).await;
        assert_eq!(r.status, 400, "{url}");
        assert_eq!(
            msg(&r),
            "Link ảnh không hợp lệ. Vui lòng nhập đường dẫn tương đối bắt đầu bằng / hoặc URL http(s):// hợp lệ."
        );
    }
    let ok = post_q(&app, &t, &bid, json!({"question_type": "single", "question": "q", "choices": ["a", "b"], "answer": "a", "image_url": "/img/a.png"})).await;
    assert_eq!(ok.status, 201);
    let empty = post_q(
        &app,
        &t,
        &bid,
        json!({"question_type": "single", "question": "  ", "choices": ["a", "b"], "answer": "a"}),
    )
    .await;
    assert_eq!(msg(&empty), "Vui lòng nhập nội dung câu hỏi.");
}

#[sqlx::test(migrations = "./migrations")]
async fn patch_revalidates_the_whole_question(pool: PgPool) {
    let (app, t, bid) = setup(pool).await;
    let created = post_q(&app, &t, &bid, json!({"question_type": "single", "question": "q", "choices": ["a", "b"], "answer": "a", "chapter": "C1"})).await;
    let uri = format!("/api/questions/{}", created.body["id"].as_str().unwrap());

    let edited = call(
        &app,
        "PATCH",
        &uri,
        Some(&t),
        Some(json!({"question": "q2", "explanation": "vì"})),
    )
    .await;
    assert_eq!(edited.status, 200);
    assert_eq!(edited.body["question"], "q2");
    assert_eq!(edited.body["chapter"], "C1");

    // changing the choices so the stored answer disappears is rejected
    let bad = call(
        &app,
        "PATCH",
        &uri,
        Some(&t),
        Some(json!({"choices": ["x", "y"]})),
    )
    .await;
    assert_eq!(bad.status, 400);
    assert_eq!(msg(&bad), "Đáp án đúng phải nằm trong danh sách lựa chọn.");

    // switching type together with a fitting answer works; null clears optional fields
    let switched = call(
        &app,
        "PATCH",
        &uri,
        Some(&t),
        Some(json!({"question_type": "fill_in_blank", "answer": "x", "chapter": null})),
    )
    .await;
    assert_eq!(switched.status, 200);
    assert!(switched.body["choices"].is_null());
    assert!(switched.body["chapter"].is_null());
}

#[sqlx::test(migrations = "./migrations")]
async fn delete_question_and_ownership(pool: PgPool) {
    let (app, t, bid) = setup(pool).await;
    let (other, _) = register(&app, "b@example.com").await;
    let created = post_q(
        &app,
        &t,
        &bid,
        json!({"question_type": "single", "question": "q", "choices": ["a", "b"], "answer": "a"}),
    )
    .await;
    let qid = created.body["id"].as_str().unwrap().to_string();
    let uri = format!("/api/questions/{qid}");

    assert_eq!(
        call(&app, "DELETE", &uri, Some(&other), None).await.status,
        404
    );
    assert_eq!(
        call(
            &app,
            "PATCH",
            &uri,
            Some(&other),
            Some(json!({"question": "x"}))
        )
        .await
        .status,
        404
    );
    assert_eq!(post_q(&app, &other, &bid, json!({"question_type": "single", "question": "q", "choices": ["a", "b"], "answer": "a"})).await.status, 404);

    let before = call(&app, "GET", "/api/banks", Some(&t), None).await;
    assert_eq!(before.body[0]["question_count"], 1);
    assert_eq!(call(&app, "DELETE", &uri, Some(&t), None).await.status, 204);
    let after = call(&app, "GET", "/api/banks", Some(&t), None).await;
    assert_eq!(after.body[0]["question_count"], 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn mistakes_list_is_empty_until_stats_exist(pool: PgPool) {
    let (app, t, bid) = setup(pool).await;
    let r = call(
        &app,
        "GET",
        &format!("/api/banks/{bid}/mistakes"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200);
    assert_eq!(r.body, json!([]));
    let (other, _) = register(&app, "b@example.com").await;
    assert_eq!(
        call(
            &app,
            "GET",
            &format!("/api/banks/{bid}/mistakes"),
            Some(&other),
            None
        )
        .await
        .status,
        404
    );
}
