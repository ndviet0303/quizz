mod common;

use std::io::Cursor;

use axum::{Router, body::Body, http::Request};
use calamine::{Reader, Xlsx, open_workbook_from_rs};
use common::{app, call, make_subject, register, send, upload};
use rust_xlsxwriter::Workbook;
use serde_json::Value;
use sqlx::PgPool;

fn seed(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/seed/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn vocab_fixture() -> Vec<u8> {
    std::fs::read(format!(
        "{}/../frontend/tests/e2e/fixtures/Tong_hop_tu_vung_IT_Nihongo.xlsx",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

async fn setup(pool: PgPool) -> (Router, String, String) {
    let app = app(pool);
    let (t, _) = register(&app, "a@example.com").await;
    let sid = make_subject(&app, &t, "ITSS").await;
    (app, t, sid)
}

async fn import_bank(app: &Router, t: &str, sid: &str, name: &str, bytes: &[u8]) -> common::Resp {
    upload(
        app,
        "/api/banks/import",
        t,
        name,
        bytes,
        &[("subject_id", sid)],
    )
    .await
}

async fn download(app: &Router, t: &str, uri: &str) -> common::Resp {
    send(
        app,
        Request::builder()
            .uri(uri)
            .header("authorization", format!("Bearer {t}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await
}

fn texts_and_answers(bank: &Value) -> Vec<(String, String)> {
    let mut v: Vec<_> = bank["questions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| {
            (
                q["question"].as_str().unwrap().to_string(),
                q["answer"].to_string(),
            )
        })
        .collect();
    v.sort();
    v
}

#[sqlx::test(migrations = "./migrations")]
async fn imports_the_reference_uml_bank(pool: PgPool) {
    let (app, t, sid) = setup(pool).await;
    let r = import_bank(&app, &t, &sid, "itss_uml.json", &seed("itss_uml.json")).await;
    assert_eq!(r.status, 201, "{}", r.body);
    assert_eq!(r.body["title"], "UML Trắc nghiệm");
    assert_eq!(r.body["questions"].as_array().unwrap().len(), 76);
    assert_eq!(r.body["templates"].as_array().unwrap().len(), 2);
    for q in r.body["questions"].as_array().unwrap() {
        assert_eq!(q["question_type"], "single");
        assert_eq!(q["difficulty"], "Trung bình");
    }
    // positions follow file order
    assert_eq!(r.body["questions"][0]["position"], 1);
    assert_eq!(r.body["questions"][75]["position"], 76);
    // the whole-bank template has a pool of all 76 questions
    let max_pool = r.body["templates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["pool_count"].as_u64().unwrap())
        .max();
    assert_eq!(max_pool, Some(76));
}

#[sqlx::test(migrations = "./migrations")]
async fn imports_the_nihongo_bank_with_numeric_difficulty(pool: PgPool) {
    let (app, t, sid) = setup(pool).await;
    let r = import_bank(&app, &t, &sid, "ITNihongo2.json", &seed("ITNihongo2.json")).await;
    assert_eq!(r.status, 201, "{}", r.body);
    assert_eq!(r.body["title"], "IT Nihongo 2");
    assert_eq!(r.body["questions"].as_array().unwrap().len(), 56);
    assert_eq!(r.body["templates"].as_array().unwrap().len(), 16);
    assert_eq!(r.body["questions"][0]["difficulty"], "1");
}

#[sqlx::test(migrations = "./migrations")]
async fn json_export_round_trips_into_another_subject(pool: PgPool) {
    let (app, t, sid) = setup(pool).await;
    let first = import_bank(&app, &t, &sid, "itss_uml.json", &seed("itss_uml.json")).await;
    let bid = first.body["id"].as_str().unwrap();

    let dl = download(&app, &t, &format!("/api/banks/{bid}/export?format=json")).await;
    assert_eq!(dl.status, 200);
    assert_eq!(dl.headers["content-type"], "application/json");
    let disposition = dl.headers["content-disposition"].to_str().unwrap();
    assert!(
        disposition.starts_with("attachment; filename=\"") && disposition.contains(".json"),
        "{disposition}"
    );
    let exported: Value = serde_json::from_slice(&dl.raw).unwrap();
    assert_eq!(exported["metadata"]["subject"], "ITSS");
    assert_eq!(exported["metadata"]["bankName"], "UML Trắc nghiệm");
    assert!(exported["examTemplates"][0]["shuffleQuestions"].is_boolean());

    let other = make_subject(&app, &t, "Other").await;
    let second = import_bank(&app, &t, &other, "again.json", &dl.raw).await;
    assert_eq!(second.status, 201, "{}", second.body);
    assert_eq!(second.body["questions"].as_array().unwrap().len(), 76);
    assert_eq!(second.body["templates"].as_array().unwrap().len(), 2);
    assert_eq!(
        texts_and_answers(&second.body),
        texts_and_answers(&first.body)
    );
    assert_ne!(second.body["id"], first.body["id"]);
}

#[sqlx::test(migrations = "./migrations")]
async fn xlsx_export_has_exact_headers_and_reimports(pool: PgPool) {
    let (app, t, sid) = setup(pool).await;
    let first = import_bank(&app, &t, &sid, "itss_uml.json", &seed("itss_uml.json")).await;
    let bid = first.body["id"].as_str().unwrap();

    let dl = download(&app, &t, &format!("/api/banks/{bid}/export?format=xlsx")).await;
    assert_eq!(dl.status, 200);
    assert_eq!(
        dl.headers["content-type"],
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
    );
    let mut wb: Xlsx<_> = open_workbook_from_rs(Cursor::new(dl.raw.clone())).unwrap();
    let range = wb.worksheet_range("Questions").unwrap();
    let header: Vec<String> = range
        .rows()
        .next()
        .unwrap()
        .iter()
        .map(|c| c.to_string())
        .collect();
    assert_eq!(
        header.join(","),
        "id,type,difficulty,chapter,question,imageUrl,choices,answer,explanation"
    );
    assert_eq!(range.rows().count(), 77);

    let other = make_subject(&app, &t, "Other").await;
    let second = import_bank(&app, &t, &other, "bank.xlsx", &dl.raw).await;
    assert_eq!(second.status, 201, "{}", second.body);
    assert_eq!(second.body["questions"].as_array().unwrap().len(), 76);
    assert_eq!(
        texts_and_answers(&second.body),
        texts_and_answers(&first.body)
    );
    assert_eq!(
        second.body["templates"].as_array().unwrap().len(),
        3,
        "xlsx banks get the default templates"
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn bad_uploads_are_rejected_with_clear_messages(pool: PgPool) {
    let (app, t, sid) = setup(pool).await;

    let bad_json = import_bank(&app, &t, &sid, "x.json", b"{nope").await;
    assert_eq!(bad_json.status, 400);
    assert_eq!(bad_json.body["error"]["message"], "Invalid JSON format");

    let wrong_type = import_bank(&app, &t, &sid, "notes.txt", b"hello").await;
    assert_eq!(wrong_type.status, 400);
    assert_eq!(
        wrong_type.body["error"]["message"],
        "Chỉ hỗ trợ file .json hoặc .xlsx tối đa 5 MB."
    );

    let big = vec![b' '; 5 * 1024 * 1024 + 10];
    let too_big = import_bank(&app, &t, &sid, "big.json", &big).await;
    assert_eq!(too_big.status, 400);
    assert_eq!(
        too_big.body["error"]["message"],
        "Chỉ hỗ trợ file .json hoặc .xlsx tối đa 5 MB."
    );

    let no_subject = import_bank(
        &app,
        &t,
        &sid,
        "x.json",
        br#"{"metadata":{"subject":"  "},"questions":[]}"#,
    )
    .await;
    assert_eq!(no_subject.status, 400);
    assert!(
        no_subject.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("metadata.subject")
    );

    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.set_name("Questions").unwrap();
    for (r, row) in [
        ["id", "question", "choices", "answer"],
        ["a", "Q1?", "x | y", "x"],
        ["b", "", "x | y", "x"],
        ["c", "Q3?", "x | y", "x"],
        ["d", "", "x | y", "y"],
    ]
    .iter()
    .enumerate()
    {
        for (c, v) in row.iter().enumerate() {
            ws.write_string(r as u32, c as u16, *v).unwrap();
        }
    }
    let missing = import_bank(&app, &t, &sid, "q.xlsx", &wb.save_to_buffer().unwrap()).await;
    assert_eq!(missing.status, 400);
    assert_eq!(
        missing.body["error"]["message"],
        "Row 3 in Questions sheet is missing \"question\" text"
    );

    // nothing was persisted by the failed imports
    let banks = call(&app, "GET", "/api/banks", Some(&t), None).await;
    assert_eq!(banks.body, serde_json::json!([]));
}

#[sqlx::test(migrations = "./migrations")]
async fn import_and_export_respect_ownership(pool: PgPool) {
    let (app, t, sid) = setup(pool).await;
    let (other, _) = register(&app, "b@example.com").await;
    let r = import_bank(&app, &other, &sid, "itss_uml.json", &seed("itss_uml.json")).await;
    assert_eq!(r.status, 404, "importing into someone else's subject");

    let ok = import_bank(&app, &t, &sid, "itss_uml.json", &seed("itss_uml.json")).await;
    let bid = ok.body["id"].as_str().unwrap();
    assert_eq!(
        download(
            &app,
            &other,
            &format!("/api/banks/{bid}/export?format=json")
        )
        .await
        .status,
        404
    );
    assert_eq!(
        download(&app, &t, &format!("/api/banks/{bid}/export?format=pdf"))
            .await
            .status,
        400
    );
    let anon = send(
        &app,
        Request::builder()
            .uri(format!("/api/banks/{bid}/export"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(anon.status, 401);
}

#[sqlx::test(migrations = "./migrations")]
async fn imports_the_vocabulary_workbook_as_a_deck(pool: PgPool) {
    let (app, t, _) = setup(pool).await;
    let r = upload(
        &app,
        "/api/decks/import",
        &t,
        "Tong_hop_tu_vung_IT_Nihongo.xlsx",
        &vocab_fixture(),
        &[("title", "IT Nihongo")],
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    assert_eq!(r.body["title"], "IT Nihongo");
    assert_eq!(r.body["is_owner"], true);
    let cards = r.body["cards"].as_array().unwrap();
    assert!(!cards.is_empty());
    assert_eq!(r.body["card_count"], cards.len());
    assert!(
        !cards[0]["front"]["kanji"]
            .as_str()
            .unwrap_or_default()
            .is_empty()
    );
    assert!(
        !cards[0]["back"]["meaning"]
            .as_str()
            .unwrap_or_default()
            .is_empty()
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn deck_json_import_export_round_trip(pool: PgPool) {
    let (app, t, _) = setup(pool).await;
    let r = upload(
        &app,
        "/api/decks/import",
        &t,
        "flashcards.json",
        &seed("flashcards.json"),
        &[],
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    assert_eq!(r.body["title"], "Từ vựng IT cơ bản");
    assert_eq!(r.body["cards"].as_array().unwrap().len(), 42);
    let id = r.body["id"].as_str().unwrap();

    for (fmt, mime) in [
        ("json", "application/json"),
        (
            "xlsx",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ),
    ] {
        let dl = download(&app, &t, &format!("/api/decks/{id}/export?format={fmt}")).await;
        assert_eq!(dl.status, 200);
        assert_eq!(dl.headers["content-type"], mime);
        let again = upload(
            &app,
            "/api/decks/import",
            &t,
            &format!("deck.{fmt}"),
            &dl.raw,
            &[],
        )
        .await;
        assert_eq!(again.status, 201, "{fmt}: {}", again.body);
        assert_eq!(again.body["cards"].as_array().unwrap().len(), 42);
        assert_eq!(again.body["cards"][0]["front"], r.body["cards"][0]["front"]);
        assert_eq!(again.body["cards"][0]["back"], r.body["cards"][0]["back"]);
    }

    let (other, _) = register(&app, "b@example.com").await;
    assert_eq!(
        download(&app, &other, &format!("/api/decks/{id}/export"))
            .await
            .status,
        404
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn deck_row_without_meaning_is_a_400(pool: PgPool) {
    let (app, t, _) = setup(pool).await;
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.set_name("Vocabulary").unwrap();
    for (r, row) in [["kanji", "meaning"], ["水", "Nước"], ["山", ""]]
        .iter()
        .enumerate()
    {
        for (c, v) in row.iter().enumerate() {
            ws.write_string(r as u32, c as u16, *v).unwrap();
        }
    }
    let r = upload(
        &app,
        "/api/decks/import",
        &t,
        "v.xlsx",
        &wb.save_to_buffer().unwrap(),
        &[],
    )
    .await;
    assert_eq!(r.status, 400);
    assert_eq!(
        r.body["error"]["message"],
        "Row 3 is missing flashcard meaning"
    );
}
