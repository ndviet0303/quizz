//! Sample content for a fresh database (design D8). Idempotent: keyed on the system account.

use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    auth::password,
    domain::{bank_io, deck_io},
    error::{AppError, AppResult},
    routes::{
        decks::insert_deck_with_cards,
        import_export::{insert_bank_with_content, insert_subject},
    },
};

pub const SEED_EMAIL: &str = "seed@exam-studio.local";
const FREEMIUM_TEMPLATE: &str = "Kiểm tra toàn bộ (76 câu)";
const DOCUMENT_TITLE: &str = "Hướng dẫn ôn tập UML";

const BANKS: [&str; 2] = [
    include_str!("../seed/ITNihongo2.json"),
    include_str!("../seed/itss_uml.json"),
];
const DECK: &str = include_str!("../seed/flashcards.json");
const DOCUMENT: &str = include_str!("../seed/documents/uml-guide.md");

fn bad_seed(what: &str, e: String) -> AppError {
    AppError::Internal(format!("seed data {what} is invalid: {e}"))
}

/// Seeds the database; returns `false` when the system account already exists.
pub async fn run_seed(pool: &PgPool) -> AppResult<bool> {
    let exists: bool =
        sqlx::query_scalar("select exists(select 1 from users where lower(email) = $1)")
            .bind(SEED_EMAIL)
            .fetch_one(pool)
            .await?;
    if exists {
        return Ok(false);
    }

    // nobody signs in as this account, so the password is random and thrown away
    let password_hash = password::hash(&hex_secret())?;
    let mut tx = pool.begin().await?;
    let user_id: Uuid = sqlx::query_scalar(
        "insert into users (email, password_hash, display_name) values ($1, $2, 'Exam Studio') returning id",
    )
    .bind(SEED_EMAIL)
    .bind(password_hash)
    .fetch_one(&mut *tx)
    .await?;

    let mut freemium_template: Option<Uuid> = None;
    for raw in BANKS {
        let parsed = bank_io::parse_bank_json(raw).map_err(|e| bad_seed("bank", e))?;
        let subject_id = insert_subject(&mut tx, user_id, &parsed.metadata.subject).await?;
        let bank_id = insert_bank_with_content(&mut tx, user_id, subject_id, &parsed, None).await?;
        sqlx::query(
            "update exam_templates set is_public = true, published_at = now(), \
             pricing = case when name = $2 then 'freemium' else 'free' end where bank_id = $1",
        )
        .bind(bank_id)
        .bind(FREEMIUM_TEMPLATE)
        .execute(&mut *tx)
        .await?;
        if let Some(id) = sqlx::query_scalar::<_, Uuid>(
            "select id from exam_templates where bank_id = $1 and name = $2",
        )
        .bind(bank_id)
        .bind(FREEMIUM_TEMPLATE)
        .fetch_optional(&mut *tx)
        .await?
        {
            freemium_template = Some(id);
        }
    }

    let deck = deck_io::parse_deck_json(DECK).map_err(|e| bad_seed("deck", e))?;
    insert_deck_with_cards(&mut tx, user_id, None, &deck, None, "public").await?;

    sqlx::query(
        "insert into study_documents (user_id, title, content_md, template_id, is_public, pricing, published_at) \
         values ($1, $2, $3, $4, true, 'freemium', now())",
    )
    .bind(user_id)
    .bind(DOCUMENT_TITLE)
    .bind(DOCUMENT.trim())
    .bind(freemium_template)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(true)
}

fn hex_secret() -> String {
    let bytes: [u8; 32] = rand::random();
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
