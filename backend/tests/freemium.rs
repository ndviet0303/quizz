mod common;

use axum::{Router, body::Body, http::Request};
use common::{app, call, make_bank, make_subject, register, seed_question};
use exam_studio_api::{build_app, config::Config};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

struct Shop {
    app: Router,
    author: String,
    template_id: String,
    /// Question ids in pool (position) order.
    ids: Vec<Uuid>,
}

/// An author with a published template over `n` questions.
async fn shop(pool: &PgPool, n: i32, pricing: &str) -> Shop {
    let app = app(pool.clone());
    let (author, user_id) = register(&app, "author@example.com").await;
    let sid = make_subject(&app, &author, "ITSS").await;
    let bank = make_bank(&app, &author, &sid, "UML").await;
    let mut ids = vec![];
    for pos in 1..=n {
        ids.push(seed_question(pool, &user_id, &bank, None, pos).await);
    }
    let t = call(
        &app,
        "POST",
        &format!("/api/banks/{bank}/templates"),
        Some(&author),
        Some(
            json!({"name": "Kiểm tra toàn bộ", "rules": [{"type": "default", "count": 1000}],
                    "shuffle_questions": false}),
        ),
    )
    .await;
    assert_eq!(t.status, 201, "{}", t.body);
    let template_id = t.body["id"].as_str().unwrap().to_string();
    let p = call(
        &app,
        "PATCH",
        &format!("/api/templates/{template_id}"),
        Some(&author),
        Some(json!({"is_public": true, "pricing": pricing})),
    )
    .await;
    assert_eq!(p.status, 200, "{}", p.body);
    Shop {
        app,
        author,
        template_id,
        ids,
    }
}

impl Shop {
    async fn detail(&self, token: Option<&str>) -> common::Resp {
        call(
            &self.app,
            "GET",
            &format!("/api/library/templates/{}", self.template_id),
            token,
            None,
        )
        .await
    }

    async fn order(&self, token: &str, item_type: &str, item_id: &str) -> common::Resp {
        call(
            &self.app,
            "POST",
            "/api/orders",
            Some(token),
            Some(json!({"item_type": item_type, "item_id": item_id})),
        )
        .await
    }

    async fn confirm(&self, token: &str, order_id: &str) -> common::Resp {
        call(
            &self.app,
            "POST",
            &format!("/api/orders/{order_id}/confirm"),
            Some(token),
            None,
        )
        .await
    }

    async fn reader(&self, email: &str) -> String {
        register(&self.app, email).await.0
    }

    /// Orders and confirms the template for `token`.
    async fn unlock(&self, token: &str) {
        let o = self.order(token, "template", &self.template_id).await;
        assert_eq!(o.status, 201, "{}", o.body);
        let c = self.confirm(token, o.body["id"].as_str().unwrap()).await;
        assert_eq!(c.status, 200, "{}", c.body);
    }
}

fn msg(r: &common::Resp) -> &str {
    r.body["error"]["message"].as_str().unwrap_or("")
}

fn count(v: &Value) -> usize {
    v["questions"].as_array().unwrap().len()
}

// ---------- entitlement and previews ----------

#[sqlx::test(migrations = "./migrations")]
async fn author_always_sees_everything(pool: PgPool) {
    let s = shop(&pool, 76, "freemium").await;
    let r = s.detail(Some(&s.author)).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["entitled"], true);
    assert_eq!(count(&r.body), 76);
    assert_eq!(
        (
            r.body["pool_count"].clone(),
            r.body["preview_count"].clone()
        ),
        (json!(76), json!(38))
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn free_templates_are_fully_open_to_anonymous_visitors(pool: PgPool) {
    let s = shop(&pool, 10, "free").await;
    let r = s.detail(None).await;
    assert_eq!(r.body["entitled"], true);
    assert_eq!(count(&r.body), 10);
}

#[sqlx::test(migrations = "./migrations")]
async fn anonymous_gets_the_first_half_and_never_the_locked_ids(pool: PgPool) {
    let s = shop(&pool, 76, "freemium").await;
    let r = s.detail(None).await;
    assert_eq!(r.body["entitled"], false);
    assert_eq!(count(&r.body), 38);
    let raw = String::from_utf8(r.raw).unwrap();
    for id in &s.ids[..38] {
        assert!(raw.contains(&id.to_string()), "preview id {id} missing");
    }
    for id in &s.ids[38..] {
        assert!(!raw.contains(&id.to_string()), "locked id {id} leaked");
    }
    // the preview is the pool prefix, in order
    let got: Vec<&str> = r.body["questions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["id"].as_str().unwrap())
        .collect();
    let want: Vec<String> = s.ids[..38].iter().map(ToString::to_string).collect();
    assert_eq!(got, want);
}

#[sqlx::test(migrations = "./migrations")]
async fn signed_in_but_locked_looks_like_anonymous(pool: PgPool) {
    let s = shop(&pool, 76, "freemium").await;
    let reader = s.reader("reader@example.com").await;
    let anon = s.detail(None).await;
    let signed = s.detail(Some(&reader)).await;
    assert_eq!(signed.body["entitled"], false);
    assert_eq!(count(&signed.body), 38);
    assert_eq!(signed.body["questions"], anon.body["questions"]);
}

#[sqlx::test(migrations = "./migrations")]
async fn odd_pools_round_the_preview_up(pool: PgPool) {
    let s = shop(&pool, 7, "freemium").await;
    assert_eq!(count(&s.detail(None).await.body), 4);
}

#[sqlx::test(migrations = "./migrations")]
async fn unlocking_opens_the_whole_pool(pool: PgPool) {
    let s = shop(&pool, 76, "freemium").await;
    let reader = s.reader("reader@example.com").await;
    s.unlock(&reader).await;
    let r = s.detail(Some(&reader)).await;
    assert_eq!(r.body["entitled"], true);
    assert_eq!(count(&r.body), 76);
    // someone else stays locked
    let other = s.reader("other@example.com").await;
    assert_eq!(count(&s.detail(Some(&other)).await.body), 38);
}

#[sqlx::test(migrations = "./migrations")]
async fn sessions_respect_the_gate(pool: PgPool) {
    let s = shop(&pool, 76, "freemium").await;
    let reader = s.reader("reader@example.com").await;
    let start = |token: String| {
        let app = s.app.clone();
        let tid = s.template_id.clone();
        async move {
            call(
                &app,
                "POST",
                "/api/sessions",
                Some(&token),
                Some(json!({"template_id": tid})),
            )
            .await
        }
    };
    let locked = start(reader.clone()).await;
    assert_eq!(locked.status, 201, "{}", locked.body);
    let ids: Vec<&str> = locked.body["questions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["id"].as_str().unwrap())
        .collect();
    assert!(ids.len() <= 38, "{} questions", ids.len());
    let preview: Vec<String> = s.ids[..38].iter().map(ToString::to_string).collect();
    assert!(ids.iter().all(|id| preview.iter().any(|p| p == id)));

    s.unlock(&reader).await;
    let full = start(reader).await;
    assert_eq!(full.body["questions"].as_array().unwrap().len(), 76);
}

// ---------- documents ----------

#[sqlx::test(migrations = "./migrations")]
async fn documents_preview_half_the_blocks(pool: PgPool) {
    let s = shop(&pool, 1, "free").await;
    let content: String = (1..=10)
        .map(|n| format!("Đoạn {n}"))
        .collect::<Vec<_>>()
        .join("\n\n");
    let d = call(
        &s.app,
        "POST",
        "/api/documents",
        Some(&s.author),
        Some(json!({"title": "Dài", "content_md": content})),
    )
    .await;
    let id = d.body["id"].as_str().unwrap().to_string();
    call(
        &s.app,
        "PATCH",
        &format!("/api/documents/{id}"),
        Some(&s.author),
        Some(json!({"is_public": true, "pricing": "freemium"})),
    )
    .await;

    let anon = call(
        &s.app,
        "GET",
        &format!("/api/library/documents/{id}"),
        None,
        None,
    )
    .await;
    assert_eq!(anon.body["entitled"], false);
    assert_eq!(
        (
            anon.body["block_count"].clone(),
            anon.body["preview_blocks"].clone()
        ),
        (json!(10), json!(5))
    );
    assert!(!anon.body["content_md"].as_str().unwrap().contains("Đoạn 6"));
    let author = call(
        &s.app,
        "GET",
        &format!("/api/library/documents/{id}"),
        Some(&s.author),
        None,
    )
    .await;
    assert_eq!(author.body["content_md"], content.as_str());

    // unlocking a document opens it for that reader
    let reader = s.reader("reader@example.com").await;
    let o = s.order(&reader, "document", &id).await;
    assert_eq!(o.status, 201, "{}", o.body);
    s.confirm(&reader, o.body["id"].as_str().unwrap()).await;
    let full = call(
        &s.app,
        "GET",
        &format!("/api/library/documents/{id}"),
        Some(&reader),
        None,
    )
    .await;
    assert_eq!(full.body["content_md"], content.as_str());
    assert_eq!(full.body["entitled"], true);
}

// ---------- orders ----------

#[sqlx::test(migrations = "./migrations")]
async fn order_create_and_repeat(pool: PgPool) {
    let s = shop(&pool, 4, "freemium").await;
    let reader = s.reader("reader@example.com").await;
    let first = s.order(&reader, "template", &s.template_id).await;
    assert_eq!(first.status, 201, "{}", first.body);
    assert_eq!(first.body["amount_vnd"], 10000);
    assert_eq!(first.body["currency"], "VND");
    assert_eq!(first.body["status"], "pending");
    assert!(!first.body["qr_payload"].as_str().unwrap().is_empty());
    assert_eq!(
        first.body["qr_payload"],
        format!(
            "vietqr-sim|EXAMSTUDIO|{}|10000|VND",
            first.body["id"].as_str().unwrap()
        )
    );
    let again = s.order(&reader, "template", &s.template_id).await;
    assert_eq!(again.status, 200);
    assert_eq!(again.body["id"], first.body["id"]);
}

#[sqlx::test(migrations = "./migrations")]
async fn order_rules(pool: PgPool) {
    let s = shop(&pool, 4, "freemium").await;
    let reader = s.reader("reader@example.com").await;

    let own = s.order(&s.author, "template", &s.template_id).await;
    assert_eq!(own.status, 400);
    assert_eq!(msg(&own), "Bạn là tác giả của nội dung này.");

    let bad_type = s.order(&reader, "deck", &s.template_id).await;
    assert_eq!(bad_type.status, 400);
    let missing = s
        .order(&reader, "template", &Uuid::new_v4().to_string())
        .await;
    assert_eq!(missing.status, 404);
    let anon = call(
        &s.app,
        "POST",
        "/api/orders",
        None,
        Some(json!({"item_type": "template", "item_id": s.template_id})),
    )
    .await;
    assert_eq!(anon.status, 401);

    // unpublished items cannot be bought, free ones do not need it
    call(
        &s.app,
        "PATCH",
        &format!("/api/templates/{}", s.template_id),
        Some(&s.author),
        Some(json!({"is_public": false})),
    )
    .await;
    let hidden = s.order(&reader, "template", &s.template_id).await;
    assert_eq!(hidden.status, 400);
    assert_eq!(msg(&hidden), "Nội dung này không cần mở khóa.");
    call(
        &s.app,
        "PATCH",
        &format!("/api/templates/{}", s.template_id),
        Some(&s.author),
        Some(json!({"is_public": true, "pricing": "free"})),
    )
    .await;
    let free = s.order(&reader, "template", &s.template_id).await;
    assert_eq!(free.status, 400);
    assert_eq!(msg(&free), "Nội dung này không cần mở khóa.");
}

#[sqlx::test(migrations = "./migrations")]
async fn confirm_unlocks_and_is_idempotent(pool: PgPool) {
    let s = shop(&pool, 6, "freemium").await;
    let reader = s.reader("reader@example.com").await;
    let o = s.order(&reader, "template", &s.template_id).await;
    let oid = o.body["id"].as_str().unwrap().to_string();

    let c = s.confirm(&reader, &oid).await;
    assert_eq!(c.status, 200, "{}", c.body);
    assert_eq!(c.body["order"]["status"], "paid");
    assert_eq!(c.body["unlocked"], true);
    let paid_at = c.body["order"]["paid_at"].clone();
    assert!(paid_at.is_string());
    let detail = s.detail(Some(&reader)).await;
    assert_eq!(
        (detail.body["entitled"].clone(), count(&detail.body)),
        (json!(true), 6)
    );

    let twice = s.confirm(&reader, &oid).await;
    assert_eq!(twice.status, 200);
    assert_eq!(twice.body["order"]["paid_at"], paid_at);
    let rows: i64 = sqlx::query_scalar("select count(*) from template_unlocks")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rows, 1);

    // ordering again is refused
    let again = s.order(&reader, "template", &s.template_id).await;
    assert_eq!(again.status, 409);
    assert_eq!(again.body["error"]["code"], "already_unlocked");

    // another user's order is invisible
    let other = s.reader("other@example.com").await;
    assert_eq!(s.confirm(&other, &oid).await.status, 404);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_template_with_unlocks_cannot_be_deleted(pool: PgPool) {
    let s = shop(&pool, 2, "freemium").await;
    let reader = s.reader("reader@example.com").await;
    s.unlock(&reader).await;
    let del = call(
        &s.app,
        "DELETE",
        &format!("/api/templates/{}", s.template_id),
        Some(&s.author),
        None,
    )
    .await;
    assert_eq!(del.status, 409);
    assert_eq!(
        msg(&del),
        "Không thể xóa mẫu đề đã có người mở khóa. Hãy chuyển mẫu đề về riêng tư."
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn a_bank_or_subject_with_unlocked_templates_cannot_be_deleted(pool: PgPool) {
    let s = shop(&pool, 2, "freemium").await;
    let reader = s.reader("reader@example.com").await;
    s.unlock(&reader).await;
    let bank: Uuid = sqlx::query_scalar("select bank_id from exam_templates where id = $1::uuid")
        .bind(&s.template_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let subject: Uuid = sqlx::query_scalar("select subject_id from question_banks where id = $1")
        .bind(bank)
        .fetch_one(&pool)
        .await
        .unwrap();
    for (path, text) in [
        (
            format!("/api/banks/{bank}"),
            "Không thể xóa ngân hàng có mẫu đề đã có người mở khóa.",
        ),
        (
            format!("/api/subjects/{subject}"),
            "Không thể xóa môn học có mẫu đề đã có người mở khóa.",
        ),
    ] {
        let del = call(&s.app, "DELETE", &path, Some(&s.author), None).await;
        assert_eq!(del.status, 409, "{}", del.body);
        assert_eq!(msg(&del), text);
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn confirm_is_403_when_simulated_payments_off(pool: PgPool) {
    let mut cfg = Config::for_tests();
    cfg.allow_simulated_payments = false;
    cfg.payment_webhook_secret = Some("hook-secret".into());
    let s = shop(&pool, 76, "freemium").await;
    let off = build_app(pool, cfg);
    let reader = s.reader("reader-off@example.com").await;
    let o = s.order(&reader, "template", &s.template_id).await;
    let url = format!("/api/orders/{}/confirm", o.body["id"].as_str().unwrap());
    let req = |secret: Option<&str>| {
        let mut b = Request::builder()
            .method("POST")
            .uri(&url)
            .header("authorization", format!("Bearer {reader}"));
        if let Some(v) = secret {
            b = b.header("x-payment-secret", v);
        }
        b.body(Body::empty()).unwrap()
    };
    assert_eq!(common::send(&off, req(None)).await.status, 403);
    assert_eq!(common::send(&off, req(Some("wrong"))).await.status, 403);
    assert_eq!(
        common::send(&off, req(Some("hook-secret"))).await.status,
        200
    );
    // webhook with no cookie/token at all
    let anon = Request::builder()
        .method("POST")
        .uri(&url)
        .header("x-payment-secret", "hook-secret")
        .body(Body::empty())
        .unwrap();
    assert_eq!(common::send(&off, anon).await.status, 200);
    let no_secret = Request::builder()
        .method("POST")
        .uri(&url)
        .body(Body::empty())
        .unwrap();
    assert_eq!(common::send(&off, no_secret).await.status, 401);
    // simulated mode enabled: no secret needed
    assert_eq!(
        s.confirm(&reader, o.body["id"].as_str().unwrap())
            .await
            .status,
        200
    );
}

async fn guest_start(s: &Shop) -> common::Resp {
    call(
        &s.app,
        "POST",
        "/api/sessions",
        None,
        Some(json!({"template_id": s.template_id})),
    )
    .await
}

#[sqlx::test(migrations = "./migrations")]
async fn guest_practices_a_free_template_without_an_account(pool: PgPool) {
    let s = shop(&pool, 4, "free").await;
    let start = guest_start(&s).await;
    assert_eq!(start.status, 201, "{}", start.body);
    assert_eq!(start.body["question_count"], 4);
    let id = start.body["id"].as_str().unwrap();

    let first = start.body["questions"][0]["id"].as_str().unwrap();
    let mut answers = serde_json::Map::new();
    answers.insert(first.to_string(), json!("x"));
    let patch = call(
        &s.app,
        "PATCH",
        &format!("/api/sessions/{id}"),
        None,
        Some(json!({"user_answers": answers})),
    )
    .await;
    assert_eq!(patch.status, 200, "{}", patch.body);

    let done = call(
        &s.app,
        "POST",
        &format!("/api/sessions/{id}/submit"),
        None,
        None,
    )
    .await;
    assert_eq!(done.status, 200, "{}", done.body);
    assert_eq!(done.body["status"], "completed");
    let again = call(&s.app, "GET", &format!("/api/sessions/{id}"), None, None).await;
    assert_eq!(again.status, 200, "{}", again.body);

    // nobody to attach per-question stats to
    let stats: i64 = sqlx::query_scalar("select count(*) from question_stats")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stats, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn guest_needs_an_account_for_freemium(pool: PgPool) {
    let s = shop(&pool, 4, "freemium").await;
    assert_eq!(guest_start(&s).await.status, 401);
}

#[sqlx::test(migrations = "./migrations")]
async fn guest_cannot_reach_a_signed_in_users_session(pool: PgPool) {
    let s = shop(&pool, 4, "free").await;
    let own = call(
        &s.app,
        "POST",
        "/api/sessions",
        Some(&s.author),
        Some(json!({"template_id": s.template_id})),
    )
    .await;
    assert_eq!(own.status, 201, "{}", own.body);
    let url = format!("/api/sessions/{}", own.body["id"].as_str().unwrap());
    assert_eq!(call(&s.app, "GET", &url, None, None).await.status, 404);
    let patch = call(
        &s.app,
        "PATCH",
        &url,
        None,
        Some(json!({"elapsed_seconds": 1})),
    )
    .await;
    assert_eq!(patch.status, 404);
    let submit = call(&s.app, "POST", &format!("{url}/submit"), None, None).await;
    assert_eq!(submit.status, 404);
}

#[sqlx::test(migrations = "./migrations")]
async fn guest_sessions_are_rate_limited_and_pruned(pool: PgPool) {
    let s = shop(&pool, 2, "free").await;
    sqlx::query(
        "insert into exam_sessions (bank_id, questions_snapshot, started_at) \
         select id, '[]'::jsonb, now() - interval '31 days' from question_banks limit 1",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(guest_start(&s).await.status, 201);
    let left: i64 = sqlx::query_scalar("select count(*) from exam_sessions where user_id is null")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 1, "the 31-day-old guest session is pruned");

    for _ in 0..19 {
        assert_eq!(guest_start(&s).await.status, 201);
    }
    assert_eq!(guest_start(&s).await.status, 429);
}
