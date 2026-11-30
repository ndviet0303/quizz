use std::collections::HashMap;

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use serde::Deserialize;
use sqlx::{PgPool, Postgres, QueryBuilder, Transaction};
use uuid::Uuid;

use crate::{
    AppState,
    auth::extractor::AuthUser,
    domain::{deck_io::ParsedDeck, leitner::box_for},
    error::{AppError, AppResult},
    extract::{ApiJson, ApiPath, double_option},
    models::{CardProgress, CardProgressOut, DeckDetail, DeckSummary, Flashcard},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/decks", get(list).post(create))
        .route("/api/decks/{id}", get(detail).patch(update).delete(remove))
        .route("/api/decks/{id}/cards", post(super::cards::create))
}

const DECK_SELECT: &str = "select d.id, d.title, d.description, d.subject_id, d.visibility, (d.user_id = $1) as is_owner, \
    (select count(*) from flashcards f where f.deck_id = d.id) as card_count, \
    (select count(*) from flashcards f where f.deck_id = d.id and not exists \
       (select 1 from card_progress p where p.card_id = f.id and p.user_id = $1 and p.next_review_at > now())) as due_count, \
    d.updated_at from flashcard_decks d";

/// Deck row plus the caller's counts; `None` when the deck is neither theirs nor public.
pub async fn deck_summary(
    pool: &PgPool,
    user_id: Uuid,
    deck_id: Uuid,
) -> AppResult<Option<DeckSummary>> {
    Ok(sqlx::query_as::<_, DeckSummary>(&format!(
        "{DECK_SELECT} where d.id = $2 and (d.user_id = $1 or d.visibility = 'public')"
    ))
    .bind(user_id)
    .bind(deck_id)
    .fetch_optional(pool)
    .await?)
}

pub async fn deck_cards(pool: &PgPool, deck_id: Uuid) -> AppResult<Vec<Flashcard>> {
    Ok(sqlx::query_as::<_, Flashcard>(
        "select id, front, back, tags, position from flashcards where deck_id = $1 order by position, id",
    )
    .bind(deck_id)
    .fetch_all(pool)
    .await?)
}

pub fn progress_out(p: &CardProgress) -> CardProgressOut {
    CardProgressOut {
        ease_factor: p.ease_factor,
        interval_days: p.interval_days,
        repetitions: p.repetitions,
        lapses: p.lapses,
        next_review_at: p.next_review_at,
        last_reviewed_at: p.last_reviewed_at,
        box_: box_for(p.interval_days),
    }
}

/// Deck with its cards for the caller (own or public deck, else 404).
pub async fn deck_detail(pool: &PgPool, user_id: Uuid, deck_id: Uuid) -> AppResult<DeckDetail> {
    let summary = deck_summary(pool, user_id, deck_id)
        .await?
        .ok_or_else(AppError::not_found)?;
    let cards = deck_cards(pool, deck_id).await?;
    let rows = sqlx::query_as::<_, CardProgress>(
        "select * from card_progress where user_id = $1 and deck_id = $2",
    )
    .bind(user_id)
    .bind(deck_id)
    .fetch_all(pool)
    .await?;
    let progress: HashMap<Uuid, CardProgressOut> =
        rows.iter().map(|p| (p.card_id, progress_out(p))).collect();
    // unseen cards sit in box 1
    let mut box_counts: HashMap<String, i64> = (1..=5).map(|b| (b.to_string(), 0)).collect();
    for card in &cards {
        let b = progress.get(&card.id).map_or(1, |p| p.box_);
        *box_counts.entry(b.to_string()).or_default() += 1;
    }
    Ok(DeckDetail {
        summary,
        cards,
        progress,
        box_counts,
    })
}

/// Inserts a deck and all its cards; `title` overrides the parsed one when given.
pub async fn insert_deck_with_cards(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    subject_id: Option<Uuid>,
    parsed: &ParsedDeck,
    title: Option<&str>,
    visibility: &str,
) -> AppResult<Uuid> {
    let deck_id: Uuid = sqlx::query_scalar(
        "insert into flashcard_decks (user_id, subject_id, title, description, version, visibility) \
         values ($1, $2, $3, $4, $5, $6) returning id",
    )
    .bind(user_id)
    .bind(subject_id)
    .bind(title.unwrap_or(&parsed.title))
    .bind(&parsed.description)
    .bind(&parsed.version)
    .bind(visibility)
    .fetch_one(&mut **tx)
    .await?;
    for (chunk_no, chunk) in parsed.cards.chunks(500).enumerate() {
        let mut qb = QueryBuilder::<Postgres>::new(
            "insert into flashcards (deck_id, user_id, front, back, tags, position) ",
        );
        qb.push_values(chunk.iter().enumerate(), |mut row, (i, card)| {
            row.push_bind(deck_id)
                .push_bind(user_id)
                .push_bind(serde_json::to_value(&card.front).unwrap_or_default())
                .push_bind(serde_json::to_value(&card.back).unwrap_or_default())
                .push_bind(&card.tags)
                .push_bind((chunk_no * 500 + i + 1) as i32);
        });
        qb.build().execute(&mut **tx).await?;
    }
    Ok(deck_id)
}

fn clean_title(title: &str) -> AppResult<String> {
    let t = title.trim();
    if !(1..=200).contains(&t.chars().count()) {
        return Err(AppError::validation("Tên bộ thẻ từ 1 đến 200 ký tự."));
    }
    Ok(t.to_string())
}

fn blank_to_none(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

async fn require_subject(pool: &PgPool, user_id: Uuid, subject_id: Uuid) -> AppResult<()> {
    let owned: bool =
        sqlx::query_scalar("select exists(select 1 from subjects where id = $1 and user_id = $2)")
            .bind(subject_id)
            .bind(user_id)
            .fetch_one(pool)
            .await?;
    if owned {
        Ok(())
    } else {
        Err(AppError::not_found())
    }
}

/// Succeeds only for the caller's own deck (other users' decks are read-only: 404).
pub async fn owned_deck(pool: &PgPool, user_id: Uuid, deck_id: Uuid) -> AppResult<()> {
    let owned: bool = sqlx::query_scalar(
        "select exists(select 1 from flashcard_decks where id = $1 and user_id = $2)",
    )
    .bind(deck_id)
    .bind(user_id)
    .fetch_one(pool)
    .await?;
    if owned {
        Ok(())
    } else {
        Err(AppError::not_found())
    }
}

async fn list(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> AppResult<Json<Vec<DeckSummary>>> {
    Ok(Json(
        sqlx::query_as::<_, DeckSummary>(&format!(
            "{DECK_SELECT} where d.user_id = $1 or d.visibility = 'public' \
             order by (d.user_id = $1) desc, d.created_at, d.id"
        ))
        .bind(user.id)
        .fetch_all(&state.pool)
        .await?,
    ))
}

#[derive(Deserialize)]
struct CreateBody {
    title: String,
    description: Option<String>,
    subject_id: Option<Uuid>,
}

async fn create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiJson(body): ApiJson<CreateBody>,
) -> AppResult<(StatusCode, Json<DeckDetail>)> {
    let title = clean_title(&body.title)?;
    if let Some(sid) = body.subject_id {
        require_subject(&state.pool, user.id, sid).await?;
    }
    let id: Uuid = sqlx::query_scalar(
        "insert into flashcard_decks (user_id, subject_id, title, description) \
         values ($1, $2, $3, $4) returning id",
    )
    .bind(user.id)
    .bind(body.subject_id)
    .bind(title)
    .bind(blank_to_none(body.description))
    .fetch_one(&state.pool)
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(deck_detail(&state.pool, user.id, id).await?),
    ))
}

async fn detail(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<Json<DeckDetail>> {
    Ok(Json(deck_detail(&state.pool, user.id, id).await?))
}

#[derive(Deserialize)]
struct PatchBody {
    title: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    description: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    subject_id: Option<Option<Uuid>>,
    visibility: Option<String>,
}

async fn update(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<PatchBody>,
) -> AppResult<Json<DeckDetail>> {
    owned_deck(&state.pool, user.id, id).await?;
    let title = body.title.as_deref().map(clean_title).transpose()?;
    if let Some(Some(sid)) = body.subject_id {
        require_subject(&state.pool, user.id, sid).await?;
    }
    if body
        .visibility
        .as_deref()
        .is_some_and(|v| v != "private" && v != "public")
    {
        return Err(AppError::validation("Chế độ hiển thị không hợp lệ."));
    }
    sqlx::query(
        "update flashcard_decks set title = coalesce($2, title), \
         description = case when $3 then $4 else description end, \
         subject_id = case when $5 then $6 else subject_id end, \
         visibility = coalesce($7, visibility) where id = $1",
    )
    .bind(id)
    .bind(title)
    .bind(body.description.is_some())
    .bind(blank_to_none(body.description.flatten()))
    .bind(body.subject_id.is_some())
    .bind(body.subject_id.flatten())
    .bind(body.visibility)
    .execute(&state.pool)
    .await?;
    Ok(Json(deck_detail(&state.pool, user.id, id).await?))
}

async fn remove(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<StatusCode> {
    let done = sqlx::query("delete from flashcard_decks where id = $1 and user_id = $2")
        .bind(id)
        .bind(user.id)
        .execute(&state.pool)
        .await?;
    if done.rows_affected() == 0 {
        return Err(AppError::not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}
