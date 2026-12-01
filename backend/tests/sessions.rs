mod common;

use axum::Router;
use common::{app, call, make_bank, make_subject, register, seed_question};
use serde_json::{Value, json};
use sqlx::PgPool;

struct Ctx {
    app: Router,
    token: String,
    user_id: String,
    bank_id: String,
}

async fn setup(pool: PgPool) -> Ctx {
    let app = app(pool);
    let (token, user_id) = register(&app, "a@example.com").await;
    let sid = make_subject(&app, &token, "Toán").await;
    let bank_id = make_bank(&app, &token, &sid, "Ngân hàng").await;
    Ctx {
        app,
        token,
        user_id,
        bank_id,
    }
}

impl Ctx {
    async fn template(&self, body: Value) -> String {
        let r = call(
            &self.app,
            "POST",
            &format!("/api/banks/{}/templates", self.bank_id),
            Some(&self.token),
            Some(body),
        )
        .await;
        assert_eq!(r.status, 201, "{}", r.body);
        r.body["id"].as_str().unwrap().to_string()
    }

    async fn ordered_template(&self, count: i64) -> String {
        self.template(json!({
            "name": "Theo thứ tự", "rules": [{"type": "default", "count": count}],
            "shuffle_questions": false, "shuffle_answers": false
        }))
        .await
    }

    async fn start(&self, template_id: &str) -> common::Resp {
        call(
            &self.app,
            "POST",
            "/api/sessions",
            Some(&self.token),
            Some(json!({"template_id": template_id})),
        )
        .await
    }

    async fn start_ok(&self, template_id: &str) -> Value {
        let r = self.start(template_id).await;
        assert_eq!(r.status, 201, "{}", r.body);
        r.body
    }

    async fn patch(&self, id: &str, body: Value) -> common::Resp {
        call(
            &self.app,
            "PATCH",
            &format!("/api/sessions/{id}"),
            Some(&self.token),
            Some(body),
        )
        .await
    }

    async fn submit(&self, id: &str) -> common::Resp {
        call(
            &self.app,
            "POST",
            &format!("/api/sessions/{id}/submit"),
            Some(&self.token),
            None,
        )
        .await
    }

    async fn get(&self, id: &str) -> Value {
        let r = call(
            &self.app,
            "GET",
            &format!("/api/sessions/{id}"),
            Some(&self.token),
            None,
        )
        .await;
        assert_eq!(r.status, 200, "{}", r.body);
        r.body
    }

    async fn add_question(&self, body: Value) -> String {
        let r = call(
            &self.app,
            "POST",
            &format!("/api/banks/{}/questions", self.bank_id),
            Some(&self.token),
            Some(body),
        )
        .await;
        assert_eq!(r.status, 201, "{}", r.body);
        r.body["id"].as_str().unwrap().to_string()
    }

    async fn mistakes(&self) -> Vec<Value> {
        let r = call(
            &self.app,
            "GET",
            &format!("/api/banks/{}/mistakes", self.bank_id),
            Some(&self.token),
            None,
        )
        .await;
        assert_eq!(r.status, 200, "{}", r.body);
        r.body.as_array().unwrap().clone()
    }
}

fn question_ids(session: &Value) -> Vec<String> {
    session["questions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["id"].as_str().unwrap().to_string())
        .collect()
}

fn msg(r: &common::Resp) -> &str {
    r.body["error"]["message"].as_str().unwrap_or("")
}

#[sqlx::test(migrations = "./migrations")]
async fn random_subset_of_ten(pool: PgPool) {
    let c = setup(pool.clone()).await;
    for n in 1..=20 {
        seed_question(&pool, &c.user_id, &c.bank_id, None, n).await;
    }
    let tid = c
        .template(json!({"name": "Ngẫu nhiên", "rules": [{"type": "default", "count": 10}]}))
        .await;
    let s = c.start_ok(&tid).await;
    let ids = question_ids(&s);
    assert_eq!(ids.len(), 10);
    assert_eq!(
        ids.iter().collect::<std::collections::HashSet<_>>().len(),
        10
    );
    assert_eq!(s["status"], "in_progress");
    assert_eq!(s["template_name"], "Ngẫu nhiên");
    assert_eq!(s["bank_title"], "Ngân hàng");
    assert_eq!(s["question_count"], 10);
}

#[sqlx::test(migrations = "./migrations")]
async fn ordered_template_keeps_bank_order(pool: PgPool) {
    let c = setup(pool.clone()).await;
    let mut expected = vec![];
    for n in 1..=5 {
        expected.push(
            seed_question(&pool, &c.user_id, &c.bank_id, None, n)
                .await
                .to_string(),
        );
    }
    let tid = c.ordered_template(5).await;
    let s = c.start_ok(&tid).await;
    assert_eq!(question_ids(&s), expected);
    assert_eq!(s["questions"][0]["choices"], json!(["A", "B"]));
}

#[sqlx::test(migrations = "./migrations")]
async fn no_matching_question_is_400(pool: PgPool) {
    let c = setup(pool).await;
    let tid = c.ordered_template(5).await;
    let r = c.start(&tid).await;
    assert_eq!(r.status, 400);
    assert_eq!(
        msg(&r),
        "Ngân hàng này chưa có câu hỏi nào phù hợp với chế độ luyện tập."
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn other_users_private_template_is_404(pool: PgPool) {
    let c = setup(pool.clone()).await;
    seed_question(&pool, &c.user_id, &c.bank_id, None, 1).await;
    let tid = c.ordered_template(1).await;
    let (other, _) = register(&c.app, "b@example.com").await;
    let r = call(
        &c.app,
        "POST",
        "/api/sessions",
        Some(&other),
        Some(json!({"template_id": tid})),
    )
    .await;
    assert_eq!(r.status, 404);
    // guests may only start free public templates; a private one looks like it doesn't exist
    let anon = call(
        &c.app,
        "POST",
        "/api/sessions",
        None,
        Some(json!({"template_id": tid})),
    )
    .await;
    assert_eq!(anon.status, 404);
}

#[sqlx::test(migrations = "./migrations")]
async fn progress_survives_a_reload_and_completed_sessions_refuse_patches(pool: PgPool) {
    let c = setup(pool.clone()).await;
    for n in 1..=3 {
        seed_question(&pool, &c.user_id, &c.bank_id, None, n).await;
    }
    let tid = c.ordered_template(3).await;
    let s = c.start_ok(&tid).await;
    let id = s["id"].as_str().unwrap();
    let ids = question_ids(&s);

    let r = c
        .patch(
            id,
            json!({"user_answers": {ids[2].clone(): "A"}, "elapsed_seconds": 42,
                   "flagged_question_ids": [ids[0].clone()]}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["attempted_count"], 1);

    let again = c.get(id).await;
    assert_eq!(again["user_answers"][&ids[2]], "A");
    assert_eq!(again["elapsed_seconds"], 42);
    assert_eq!(again["flagged_question_ids"], json!([ids[0]]));

    // answers for questions outside the snapshot are rejected
    let bad = c
        .patch(id, json!({"user_answers": {uuid_str(): "A"}}))
        .await;
    assert_eq!(bad.status, 400);

    assert_eq!(c.submit(id).await.status, 200);
    let late = c.patch(id, json!({"elapsed_seconds": 1})).await;
    assert_eq!(late.status, 409);
    assert_eq!(msg(&late), "Phiên thi đã hoàn thành.");
}

fn uuid_str() -> String {
    uuid::Uuid::new_v4().to_string()
}

#[sqlx::test(migrations = "./migrations")]
async fn list_filters_and_delete(pool: PgPool) {
    let c = setup(pool.clone()).await;
    seed_question(&pool, &c.user_id, &c.bank_id, None, 1).await;
    let tid = c.ordered_template(1).await;
    let first = c.start_ok(&tid).await;
    let second = c.start_ok(&tid).await;
    c.submit(first["id"].as_str().unwrap()).await;

    let list = |q: &'static str| {
        let c = &c;
        async move {
            call(
                &c.app,
                "GET",
                &format!("/api/sessions{q}"),
                Some(&c.token),
                None,
            )
            .await
            .body
        }
    };
    assert_eq!(list("").await.as_array().unwrap().len(), 2);
    let done = list("?status=completed").await;
    assert_eq!(done.as_array().unwrap().len(), 1);
    assert_eq!(done[0]["id"], first["id"]);
    let open = list("?status=in_progress").await;
    assert_eq!(open[0]["id"], second["id"]);
    let bad = call(
        &c.app,
        "GET",
        "/api/sessions?status=nope",
        Some(&c.token),
        None,
    )
    .await;
    assert_eq!(bad.status, 400);

    let id = second["id"].as_str().unwrap();
    let del = call(
        &c.app,
        "DELETE",
        &format!("/api/sessions/{id}"),
        Some(&c.token),
        None,
    )
    .await;
    assert_eq!(del.status, 204);
    let gone = call(
        &c.app,
        "GET",
        &format!("/api/sessions/{id}"),
        Some(&c.token),
        None,
    )
    .await;
    assert_eq!(gone.status, 404);
}

#[sqlx::test(migrations = "./migrations")]
async fn freemium_template_gives_non_entitled_users_half(pool: PgPool) {
    let c = setup(pool.clone()).await;
    for n in 1..=5 {
        seed_question(&pool, &c.user_id, &c.bank_id, None, n).await;
    }
    let tid = c.ordered_template(5).await;
    let publish = call(
        &c.app,
        "PATCH",
        &format!("/api/templates/{tid}"),
        Some(&c.token),
        Some(json!({"is_public": true, "pricing": "freemium"})),
    )
    .await;
    assert_eq!(publish.status, 200, "{}", publish.body);

    // the author sees everything
    assert_eq!(c.start_ok(&tid).await["question_count"], 5);

    let (other, _) = register(&c.app, "b@example.com").await;
    let r = call(
        &c.app,
        "POST",
        "/api/sessions",
        Some(&other),
        Some(json!({"template_id": tid})),
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    assert_eq!(r.body["question_count"], 3, "ceil(5 / 2)");
}

// ---------- submit ----------

/// Answers every question in `session` with the given map of question text -> answer.
async fn answer(c: &Ctx, session: &Value, by_text: &[(&str, Value)]) {
    let mut answers = serde_json::Map::new();
    for q in session["questions"].as_array().unwrap() {
        if let Some((_, a)) = by_text
            .iter()
            .find(|(t, _)| *t == q["question"].as_str().unwrap())
        {
            answers.insert(q["id"].as_str().unwrap().to_string(), a.clone());
        }
    }
    let r = c
        .patch(
            session["id"].as_str().unwrap(),
            json!({"user_answers": answers}),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
}

#[sqlx::test(migrations = "./migrations")]
async fn mixed_answers_are_scored(pool: PgPool) {
    let c = setup(pool.clone()).await;
    for n in 1..=4 {
        seed_question(&pool, &c.user_id, &c.bank_id, None, n).await;
    }
    let tid = c.ordered_template(4).await;
    let s = c.start_ok(&tid).await;
    answer(
        &c,
        &s,
        &[
            ("Question 1", json!("A")),
            ("Question 2", json!("A")),
            ("Question 3", json!("B")),
        ],
    )
    .await;
    let r = c.submit(s["id"].as_str().unwrap()).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["correct_count"], 2);
    assert_eq!(r.body["wrong_count"], 1);
    assert_eq!(r.body["unattempted_count"], 1);
    assert_eq!(r.body["score"], 50.0);
    assert_eq!(r.body["status"], "completed");
    assert!(r.body["ended_at"].is_string());
}

#[sqlx::test(migrations = "./migrations")]
async fn text_answers_are_normalised(pool: PgPool) {
    let c = setup(pool).await;
    c.add_question(
        json!({"question_type": "fill_in_blank", "question": "Thủ đô?", "answer": "Hà Nội"}),
    )
    .await;
    let tid = c.ordered_template(1).await;
    let s = c.start_ok(&tid).await;
    answer(&c, &s, &[("Thủ đô?", json!("  hà   nội "))]).await;
    let r = c.submit(s["id"].as_str().unwrap()).await;
    assert_eq!(r.body["correct_count"], 1, "{}", r.body);
    assert_eq!(r.body["score"], 100.0);
}

#[sqlx::test(migrations = "./migrations")]
async fn multiple_choice_compares_sets(pool: PgPool) {
    let c = setup(pool).await;
    c.add_question(
        json!({"question_type": "multiple", "question": "Chọn a và c",
                          "choices": ["a", "b", "c"], "answer": ["a", "c"]}),
    )
    .await;
    let tid = c.ordered_template(1).await;
    let right = c.start_ok(&tid).await;
    answer(&c, &right, &[("Chọn a và c", json!(["c", "a"]))]).await;
    let r = c.submit(right["id"].as_str().unwrap()).await;
    assert_eq!(r.body["correct_count"], 1, "{}", r.body);

    let partial = c.start_ok(&tid).await;
    answer(&c, &partial, &[("Chọn a và c", json!(["a"]))]).await;
    let r = c.submit(partial["id"].as_str().unwrap()).await;
    assert_eq!(
        (
            r.body["correct_count"].clone(),
            r.body["wrong_count"].clone()
        ),
        (json!(0), json!(1))
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn late_submit_clamps_elapsed_to_the_limit(pool: PgPool) {
    let c = setup(pool.clone()).await;
    seed_question(&pool, &c.user_id, &c.bank_id, None, 1).await;
    let tid = c
        .template(
            json!({"name": "Thi thử", "mode": "exam", "time_limit_seconds": 600,
                         "rules": [{"type": "default", "count": 1}]}),
        )
        .await;
    let s = c.start_ok(&tid).await;
    assert_eq!(s["time_limit_seconds"], 600);
    let id = s["id"].as_str().unwrap();
    c.patch(id, json!({"elapsed_seconds": 650})).await;
    let r = c.submit(id).await;
    assert_eq!(r.body["elapsed_seconds"], 600);
    assert_eq!(r.body["unattempted_count"], 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn double_submit_returns_the_same_result(pool: PgPool) {
    let c = setup(pool.clone()).await;
    seed_question(&pool, &c.user_id, &c.bank_id, None, 1).await;
    let tid = c.ordered_template(1).await;
    let s = c.start_ok(&tid).await;
    answer(&c, &s, &[("Question 1", json!("A"))]).await;
    let id = s["id"].as_str().unwrap();
    let first = c.submit(id).await;
    let second = c.submit(id).await;
    assert_eq!(second.status, 200);
    assert_eq!(first.body["score"], second.body["score"]);
    assert_eq!(first.body["ended_at"], second.body["ended_at"]);
    // stats were counted once
    let stats = c.mistakes().await;
    assert!(stats.is_empty(), "a correct answer is not a mistake");
    let attempts: i32 = sqlx::query_scalar("select attempts from question_stats")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(attempts, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn editing_a_question_does_not_change_existing_sessions(pool: PgPool) {
    let c = setup(pool.clone()).await;
    let qid = seed_question(&pool, &c.user_id, &c.bank_id, None, 1).await;
    let tid = c.ordered_template(1).await;
    let s = c.start_ok(&tid).await;
    let edit = call(
        &c.app,
        "PATCH",
        &format!("/api/questions/{qid}"),
        Some(&c.token),
        Some(json!({"question": "Nội dung mới"})),
    )
    .await;
    assert_eq!(edit.status, 200, "{}", edit.body);
    let again = c.get(s["id"].as_str().unwrap()).await;
    assert_eq!(again["questions"][0]["question"], "Question 1");
}

#[sqlx::test(migrations = "./migrations")]
async fn stats_accumulate_across_submits(pool: PgPool) {
    let c = setup(pool.clone()).await;
    for n in 1..=2 {
        seed_question(&pool, &c.user_id, &c.bank_id, None, n).await;
    }
    let tid = c.ordered_template(2).await;

    // Q (Question 1) wrong, R (Question 2) flagged but unanswered
    let s = c.start_ok(&tid).await;
    let ids = question_ids(&s);
    answer(&c, &s, &[("Question 1", json!("B"))]).await;
    c.patch(
        s["id"].as_str().unwrap(),
        json!({"flagged_question_ids": [ids[1].clone()]}),
    )
    .await;
    c.submit(s["id"].as_str().unwrap()).await;

    let rows = c.mistakes().await;
    let find = |id: &str| {
        rows.iter()
            .find(|r| r["question_id"] == id)
            .unwrap()
            .clone()
    };
    let q = find(&ids[0]);
    assert_eq!(
        (q["attempts"].clone(), q["wrong_count"].clone()),
        (json!(1), json!(1))
    );
    let r = find(&ids[1]);
    assert_eq!(
        (r["attempts"].clone(), r["wrong_count"].clone()),
        (json!(0), json!(0))
    );
    assert_eq!(r["is_flagged"], true);

    // later, Q is answered correctly
    let s2 = c.start_ok(&tid).await;
    answer(&c, &s2, &[("Question 1", json!("A"))]).await;
    c.submit(s2["id"].as_str().unwrap()).await;
    let rows = c.mistakes().await;
    let q = rows
        .iter()
        .find(|r| r["question_id"] == ids[0].as_str())
        .unwrap();
    assert_eq!(
        (q["attempts"].clone(), q["wrong_count"].clone()),
        (json!(2), json!(1))
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn submit_survives_a_deleted_question(pool: PgPool) {
    let c = setup(pool.clone()).await;
    let qid = seed_question(&pool, &c.user_id, &c.bank_id, None, 1).await;
    let tid = c.ordered_template(1).await;
    let s = c.start_ok(&tid).await;
    answer(&c, &s, &[("Question 1", json!("B"))]).await;
    let del = call(
        &c.app,
        "DELETE",
        &format!("/api/questions/{qid}"),
        Some(&c.token),
        None,
    )
    .await;
    assert_eq!(del.status, 204);
    let r = c.submit(s["id"].as_str().unwrap()).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["wrong_count"], 1);
}

// ---------- mistake drill and interleaved mix ----------

/// Runs an ordered session over the whole bank answering every question wrong ("B").
async fn answer_all_wrong(c: &Ctx, count: i64) {
    let tid = c.ordered_template(count).await;
    let s = c.start_ok(&tid).await;
    let mut answers = serde_json::Map::new();
    for id in question_ids(&s) {
        answers.insert(id, json!("B"));
    }
    c.patch(s["id"].as_str().unwrap(), json!({"user_answers": answers}))
        .await;
    assert_eq!(c.submit(s["id"].as_str().unwrap()).await.status, 200);
}

async fn post_bank(c: &Ctx, path: &str, extra: Value) -> common::Resp {
    let mut body = json!({"bank_id": c.bank_id});
    if let (Some(b), Some(e)) = (body.as_object_mut(), extra.as_object()) {
        b.extend(e.clone());
    }
    call(&c.app, "POST", path, Some(&c.token), Some(body)).await
}

#[sqlx::test(migrations = "./migrations")]
async fn mistake_drill_is_built_from_wrong_answers(pool: PgPool) {
    let c = setup(pool.clone()).await;
    for n in 1..=5 {
        seed_question(&pool, &c.user_id, &c.bank_id, None, n).await;
    }
    answer_all_wrong(&c, 5).await;
    let r = post_bank(&c, "/api/sessions/mistakes", json!({})).await;
    assert_eq!(r.status, 201, "{}", r.body);
    assert_eq!(r.body["question_count"], 5);
    assert_eq!(r.body["mode"], "practice");
    assert_eq!(r.body["source"], "mistake");
    assert_eq!(r.body["template_name"], "Ôn tập 5 câu hay sai");
}

#[sqlx::test(migrations = "./migrations")]
async fn mistake_drill_without_mistakes_is_400(pool: PgPool) {
    let c = setup(pool.clone()).await;
    seed_question(&pool, &c.user_id, &c.bank_id, None, 1).await;
    let r = post_bank(&c, "/api/sessions/mistakes", json!({})).await;
    assert_eq!(r.status, 400);
    assert_eq!(
        msg(&r),
        "Bạn chưa có câu hỏi nào trả lời sai trong ngân hàng này."
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn mistake_drill_skips_deleted_questions(pool: PgPool) {
    let c = setup(pool.clone()).await;
    let first = seed_question(&pool, &c.user_id, &c.bank_id, None, 1).await;
    seed_question(&pool, &c.user_id, &c.bank_id, None, 2).await;
    answer_all_wrong(&c, 2).await;
    let del = call(
        &c.app,
        "DELETE",
        &format!("/api/questions/{first}"),
        Some(&c.token),
        None,
    )
    .await;
    assert_eq!(del.status, 204);
    assert_eq!(c.mistakes().await.len(), 1);
    let r = post_bank(&c, "/api/sessions/mistakes", json!({})).await;
    assert_eq!(r.status, 201, "{}", r.body);
    assert_eq!(r.body["question_count"], 1);
    assert_eq!(r.body["template_name"], "Ôn tập 1 câu hay sai");
}

#[sqlx::test(migrations = "./migrations")]
async fn mistake_drill_of_another_users_bank_is_404(pool: PgPool) {
    let c = setup(pool).await;
    let (other, _) = register(&c.app, "b@example.com").await;
    let r = call(
        &c.app,
        "POST",
        "/api/sessions/mistakes",
        Some(&other),
        Some(json!({"bank_id": c.bank_id})),
    )
    .await;
    assert_eq!(r.status, 404);
}

#[sqlx::test(migrations = "./migrations")]
async fn mix_alternates_chapters(pool: PgPool) {
    let c = setup(pool.clone()).await;
    for (i, ch) in ["A", "B", "C"].iter().enumerate() {
        for n in 1..=4 {
            seed_question(&pool, &c.user_id, &c.bank_id, Some(ch), (i as i32) * 10 + n).await;
        }
    }
    let r = post_bank(&c, "/api/sessions/mix", json!({"count": 9})).await;
    assert_eq!(r.status, 201, "{}", r.body);
    assert_eq!(r.body["question_count"], 9);
    assert_eq!(r.body["source"], "mix");
    assert_eq!(r.body["mode"], "practice");
    assert_eq!(r.body["template_name"], "Trộn xen kẽ 9 câu · 3 chương");
    let chapters: Vec<&str> = r.body["questions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["chapter"].as_str().unwrap())
        .collect();
    assert!(chapters.windows(2).all(|w| w[0] != w[1]), "{chapters:?}");

    // default count is 20, capped by what exists
    let all = post_bank(&c, "/api/sessions/mix", json!({})).await;
    assert_eq!(all.body["question_count"], 12);
}

#[sqlx::test(migrations = "./migrations")]
async fn mix_needs_two_chapters_and_a_sane_count(pool: PgPool) {
    let c = setup(pool.clone()).await;
    for n in 1..=3 {
        seed_question(&pool, &c.user_id, &c.bank_id, Some("A"), n).await;
    }
    let one = post_bank(&c, "/api/sessions/mix", json!({})).await;
    assert_eq!(one.status, 400);
    assert_eq!(msg(&one), "Ngân hàng cần ít nhất 2 chương để trộn xen kẽ.");
    for bad in [0, 201, -5] {
        let r = post_bank(&c, "/api/sessions/mix", json!({"count": bad})).await;
        assert_eq!(r.status, 400, "count {bad}");
        assert_eq!(msg(&r), "Số câu phải từ 1 đến 200.");
    }
}
