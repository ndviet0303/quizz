mod common;

use axum::Router;
use common::{app, call, register};
use serde_json::{Value, json};
use sqlx::PgPool;

fn msg(r: &common::Resp) -> &str {
    r.body["error"]["message"].as_str().unwrap_or("")
}

async fn make_deck(app: &Router, token: &str, title: &str) -> String {
    let r = call(
        app,
        "POST",
        "/api/decks",
        Some(token),
        Some(json!({"title": title})),
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    r.body["id"].as_str().unwrap().to_string()
}

async fn add_card(app: &Router, token: &str, deck: &str, kanji: &str) -> String {
    let r = call(
        app,
        "POST",
        &format!("/api/decks/{deck}/cards"),
        Some(token),
        Some(json!({"front": {"kanji": kanji, "hiragana": "じょうほう"}, "back": {"meaning": "thông tin"}})),
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    r.body["id"].as_str().unwrap().to_string()
}

async fn get_deck(app: &Router, token: &str, deck: &str) -> Value {
    let r = call(app, "GET", &format!("/api/decks/{deck}"), Some(token), None).await;
    assert_eq!(r.status, 200, "{}", r.body);
    r.body
}

async fn review(app: &Router, token: &str, card: &str, rating: &str) -> common::Resp {
    call(
        app,
        "POST",
        &format!("/api/cards/{card}/review"),
        Some(token),
        Some(json!({"rating": rating})),
    )
    .await
}

#[sqlx::test(migrations = "./migrations")]
async fn create_deck_and_card(pool: PgPool) {
    let app = app(pool);
    let (t, _) = register(&app, "a@example.com").await;
    let deck = make_deck(&app, &t, "JLPT N3").await;
    let card = add_card(&app, &t, &deck, "情報").await;
    let d = get_deck(&app, &t, &deck).await;
    assert_eq!(
        (d["card_count"].clone(), d["due_count"].clone()),
        (json!(1), json!(1))
    );
    assert_eq!(d["is_owner"], true);
    assert_eq!(d["cards"][0]["id"], card.as_str());
    assert_eq!(d["cards"][0]["position"], 1);
    assert_eq!(
        d["box_counts"],
        json!({"1": 1, "2": 0, "3": 0, "4": 0, "5": 0})
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn card_validation_messages(pool: PgPool) {
    let app = app(pool);
    let (t, _) = register(&app, "a@example.com").await;
    let deck = make_deck(&app, &t, "D").await;
    let url = format!("/api/decks/{deck}/cards");
    let empty = call(
        &app,
        "POST",
        &url,
        Some(&t),
        Some(json!({"front": {}, "back": {"meaning": "x"}})),
    )
    .await;
    assert_eq!(empty.status, 400);
    assert_eq!(msg(&empty), "Mặt trước thẻ phải có nội dung");
    let no_meaning = call(
        &app,
        "POST",
        &url,
        Some(&t),
        Some(json!({"front": {"text": "a"}, "back": {"meaning": "  "}})),
    )
    .await;
    assert_eq!(no_meaning.status, 400);
    assert_eq!(msg(&no_meaning), "Nghĩa của thẻ không được để trống");

    let card = add_card(&app, &t, &deck, "情報").await;
    let bad = call(
        &app,
        "PATCH",
        &format!("/api/cards/{card}"),
        Some(&t),
        Some(json!({"front": {}})),
    )
    .await;
    assert_eq!(bad.status, 400);
    let ok = call(
        &app,
        "PATCH",
        &format!("/api/cards/{card}"),
        Some(&t),
        Some(json!({"back": {"meaning": "tin tức"}})),
    )
    .await;
    assert_eq!(ok.status, 200, "{}", ok.body);
    assert_eq!(ok.body["back"]["meaning"], "tin tức");
    assert_eq!(
        ok.body["front"]["kanji"], "情報",
        "front is untouched by a back-only patch"
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn other_users_public_deck_is_read_only(pool: PgPool) {
    let app = app(pool);
    let (a, _) = register(&app, "a@example.com").await;
    let (b, _) = register(&app, "b@example.com").await;
    let deck = make_deck(&app, &a, "Mẫu").await;
    let card = add_card(&app, &a, &deck, "情報").await;
    let publish = call(
        &app,
        "PATCH",
        &format!("/api/decks/{deck}"),
        Some(&a),
        Some(json!({"visibility": "public"})),
    )
    .await;
    assert_eq!(publish.status, 200, "{}", publish.body);

    // B can read the deck but not change it
    let seen = get_deck(&app, &b, &deck).await;
    assert_eq!(seen["is_owner"], false);
    let post = call(
        &app,
        "POST",
        &format!("/api/decks/{deck}/cards"),
        Some(&b),
        Some(json!({"front": {"text": "x"}, "back": {"meaning": "y"}})),
    )
    .await;
    assert_eq!(post.status, 404);
    let patch = call(
        &app,
        "PATCH",
        &format!("/api/cards/{card}"),
        Some(&b),
        Some(json!({"tags": ["x"]})),
    )
    .await;
    assert_eq!(patch.status, 404);
    let del = call(
        &app,
        "DELETE",
        &format!("/api/cards/{card}"),
        Some(&b),
        None,
    )
    .await;
    assert_eq!(del.status, 404);
    let del_deck = call(
        &app,
        "DELETE",
        &format!("/api/decks/{deck}"),
        Some(&b),
        None,
    )
    .await;
    assert_eq!(del_deck.status, 404);

    // a private deck is invisible to B
    let private = make_deck(&app, &a, "Riêng").await;
    let r = call(
        &app,
        "GET",
        &format!("/api/decks/{private}"),
        Some(&b),
        None,
    )
    .await;
    assert_eq!(r.status, 404);

    // list = own decks first, then public decks of others
    let list = call(&app, "GET", "/api/decks", Some(&b), None).await;
    let rows = list.body.as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["title"], "Mẫu");
    let mine = call(&app, "GET", "/api/decks", Some(&a), None).await;
    assert_eq!(mine.body.as_array().unwrap().len(), 2);
}

#[sqlx::test(migrations = "./migrations")]
async fn progress_is_per_user_and_boxes_follow_the_interval(pool: PgPool) {
    let app = app(pool);
    let (a, _) = register(&app, "a@example.com").await;
    let (b, _) = register(&app, "b@example.com").await;
    let deck = make_deck(&app, &a, "Mẫu").await;
    let card = add_card(&app, &a, &deck, "情報").await;
    call(
        &app,
        "PATCH",
        &format!("/api/decks/{deck}"),
        Some(&a),
        Some(json!({"visibility": "public"})),
    )
    .await;

    // A: good -> interval 1 (box 2)
    let r = review(&app, &a, &card, "good").await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(
        (r.body["interval_days"].clone(), r.body["box"].clone()),
        (json!(1), json!(2))
    );
    assert_eq!(r.body["repetitions"], 1);
    // easy on the second review -> round(6 * 1.3) = 8 (box 4)
    let r = review(&app, &a, &card, "easy").await;
    assert_eq!(
        (r.body["interval_days"].clone(), r.body["box"].clone()),
        (json!(8), json!(4))
    );
    // again resets to box 1
    let r = review(&app, &a, &card, "again").await;
    assert_eq!(
        (r.body["interval_days"].clone(), r.body["box"].clone()),
        (json!(0), json!(1))
    );
    assert_eq!(r.body["lapses"], 1);

    // progress shows up for A only
    let for_a = get_deck(&app, &a, &deck).await;
    assert_eq!(for_a["progress"][&card]["lapses"], 1);
    let for_b = get_deck(&app, &b, &deck).await;
    assert!(for_b["progress"].as_object().unwrap().is_empty());
    assert_eq!(for_b["due_count"], 1);

    // B reviews the same public card independently
    let r = review(&app, &b, &card, "good").await;
    assert_eq!(r.status, 200);
    assert_eq!(r.body["repetitions"], 1);
    let for_a_again = get_deck(&app, &a, &deck).await;
    assert_eq!(for_a_again["progress"][&card]["repetitions"], 0);
    let for_b_again = get_deck(&app, &b, &deck).await;
    assert_eq!(
        for_b_again["due_count"], 0,
        "reviewed for a day, nothing due"
    );
    assert_eq!(for_b_again["box_counts"]["2"], 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn review_needs_access_and_a_valid_rating(pool: PgPool) {
    let app = app(pool);
    let (a, _) = register(&app, "a@example.com").await;
    let (b, _) = register(&app, "b@example.com").await;
    let deck = make_deck(&app, &a, "Riêng").await;
    let card = add_card(&app, &a, &deck, "情報").await;
    assert_eq!(review(&app, &b, &card, "good").await.status, 404);
    assert_eq!(review(&app, &a, &card, "meh").await.status, 400);
}

#[sqlx::test(migrations = "./migrations")]
async fn patch_and_delete_deck(pool: PgPool) {
    let app = app(pool.clone());
    let (a, _) = register(&app, "a@example.com").await;
    let deck = make_deck(&app, &a, "Cũ").await;
    let card = add_card(&app, &a, &deck, "情報").await;
    review(&app, &a, &card, "good").await;

    let r = call(
        &app,
        "PATCH",
        &format!("/api/decks/{deck}"),
        Some(&a),
        Some(json!({"title": "Mới", "description": "mô tả"})),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(
        (r.body["title"].clone(), r.body["description"].clone()),
        (json!("Mới"), json!("mô tả"))
    );
    let r = call(
        &app,
        "PATCH",
        &format!("/api/decks/{deck}"),
        Some(&a),
        Some(json!({"description": null})),
    )
    .await;
    assert_eq!(r.body["description"], Value::Null);
    assert_eq!(r.body["title"], "Mới");
    let bad = call(
        &app,
        "PATCH",
        &format!("/api/decks/{deck}"),
        Some(&a),
        Some(json!({"visibility": "friends"})),
    )
    .await;
    assert_eq!(bad.status, 400);
    let blank = call(
        &app,
        "PATCH",
        &format!("/api/decks/{deck}"),
        Some(&a),
        Some(json!({"title": "  "})),
    )
    .await;
    assert_eq!(blank.status, 400);

    let del = call(
        &app,
        "DELETE",
        &format!("/api/decks/{deck}"),
        Some(&a),
        None,
    )
    .await;
    assert_eq!(del.status, 204);
    let cards: i64 = sqlx::query_scalar("select count(*) from flashcards")
        .fetch_one(&pool)
        .await
        .unwrap();
    let progress: i64 = sqlx::query_scalar("select count(*) from card_progress")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!((cards, progress), (0, 0), "cards and progress cascade");
}

#[sqlx::test(migrations = "./migrations")]
async fn deleting_a_card_keeps_the_rest(pool: PgPool) {
    let app = app(pool);
    let (a, _) = register(&app, "a@example.com").await;
    let deck = make_deck(&app, &a, "D").await;
    let first = add_card(&app, &a, &deck, "一").await;
    let second = add_card(&app, &a, &deck, "二").await;
    let del = call(
        &app,
        "DELETE",
        &format!("/api/cards/{first}"),
        Some(&a),
        None,
    )
    .await;
    assert_eq!(del.status, 204);
    let d = get_deck(&app, &a, &deck).await;
    assert_eq!(d["card_count"], 1);
    assert_eq!(d["cards"][0]["id"], second.as_str());
}
