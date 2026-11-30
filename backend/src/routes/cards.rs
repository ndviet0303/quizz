use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{patch, post},
};
use serde::Deserialize;
use uuid::Uuid;

use super::decks::{owned_deck, progress_out};
use crate::{
    AppState,
    auth::extractor::AuthUser,
    domain::{
        deck_io::{CardBack, CardFront, CardInput},
        sm2::{self, Progress, Rating},
    },
    error::{AppError, AppResult},
    extract::{ApiJson, ApiPath},
    models::{CardProgress, CardProgressOut, Flashcard},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/cards/{id}", patch(update).delete(remove))
        .route("/api/cards/{id}/review", post(review))
}

const CARD_COLS: &str = "id, front, back, tags, position";

pub async fn create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(deck_id): ApiPath<Uuid>,
    ApiJson(input): ApiJson<CardInput>,
) -> AppResult<(StatusCode, Json<Flashcard>)> {
    owned_deck(&state.pool, user.id, deck_id).await?;
    let card = input.validate().map_err(AppError::validation)?;
    let created = sqlx::query_as::<_, Flashcard>(&format!(
        "insert into flashcards (deck_id, user_id, front, back, tags, position) \
         values ($1, $2, $3, $4, $5, \
                 (select coalesce(max(position), 0) + 1 from flashcards where deck_id = $1)) \
         returning {CARD_COLS}"
    ))
    .bind(deck_id)
    .bind(user.id)
    .bind(serde_json::to_value(&card.front).unwrap_or_default())
    .bind(serde_json::to_value(&card.back).unwrap_or_default())
    .bind(&card.tags)
    .fetch_one(&state.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(created)))
}

#[derive(Deserialize)]
struct PatchBody {
    front: Option<CardFront>,
    back: Option<CardBack>,
    tags: Option<Vec<String>>,
}

async fn update(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<PatchBody>,
) -> AppResult<Json<Flashcard>> {
    let current = sqlx::query_as::<_, Flashcard>(&format!(
        "select {CARD_COLS} from flashcards f where id = $1 and exists \
         (select 1 from flashcard_decks d where d.id = f.deck_id and d.user_id = $2)"
    ))
    .bind(id)
    .bind(user.id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(AppError::not_found)?;
    // front/back replace the whole side; the merged card is re-validated
    let merged = CardInput {
        front: body
            .front
            .or_else(|| serde_json::from_value(current.front).ok())
            .unwrap_or_default(),
        back: body
            .back
            .or_else(|| serde_json::from_value(current.back).ok())
            .unwrap_or_default(),
        tags: body.tags.unwrap_or(current.tags),
    }
    .validate()
    .map_err(AppError::validation)?;
    let saved = sqlx::query_as::<_, Flashcard>(&format!(
        "update flashcards set front = $2, back = $3, tags = $4 where id = $1 returning {CARD_COLS}"
    ))
    .bind(id)
    .bind(serde_json::to_value(&merged.front).unwrap_or_default())
    .bind(serde_json::to_value(&merged.back).unwrap_or_default())
    .bind(&merged.tags)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(saved))
}

async fn remove(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<StatusCode> {
    let done = sqlx::query(
        "delete from flashcards f where f.id = $1 and exists \
         (select 1 from flashcard_decks d where d.id = f.deck_id and d.user_id = $2)",
    )
    .bind(id)
    .bind(user.id)
    .execute(&state.pool)
    .await?;
    if done.rows_affected() == 0 {
        return Err(AppError::not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct ReviewBody {
    rating: Rating,
}

async fn review(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<ReviewBody>,
) -> AppResult<Json<CardProgressOut>> {
    // reviewing is allowed on own decks and on any public deck
    let deck_id: Uuid = sqlx::query_scalar(
        "select f.deck_id from flashcards f join flashcard_decks d on d.id = f.deck_id \
         where f.id = $1 and (d.user_id = $2 or d.visibility = 'public')",
    )
    .bind(id)
    .bind(user.id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(AppError::not_found)?;
    let prev = sqlx::query_as::<_, CardProgress>(
        "select * from card_progress where user_id = $1 and card_id = $2",
    )
    .bind(user.id)
    .bind(id)
    .fetch_optional(&state.pool)
    .await?;
    let prev_state = prev.as_ref().map(|p| Progress {
        ease_factor: p.ease_factor,
        interval_days: p.interval_days,
        repetitions: p.repetitions,
        lapses: p.lapses,
        next_review_at: p.next_review_at,
        last_reviewed_at: p.last_reviewed_at,
    });
    let next = sm2::next_review(prev_state.as_ref(), body.rating, chrono::Utc::now());
    let saved = sqlx::query_as::<_, CardProgress>(
        "insert into card_progress (user_id, card_id, deck_id, ease_factor, interval_days, repetitions, \
         lapses, next_review_at, last_reviewed_at) values ($1, $2, $3, $4, $5, $6, $7, $8, $9) \
         on conflict (user_id, card_id) do update set ease_factor = excluded.ease_factor, \
         interval_days = excluded.interval_days, repetitions = excluded.repetitions, \
         lapses = excluded.lapses, next_review_at = excluded.next_review_at, \
         last_reviewed_at = excluded.last_reviewed_at returning *",
    )
    .bind(user.id)
    .bind(id)
    .bind(deck_id)
    .bind(next.ease_factor)
    .bind(next.interval_days)
    .bind(next.repetitions)
    .bind(next.lapses)
    .bind(next.next_review_at)
    .bind(next.last_reviewed_at)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(progress_out(&saved)))
}
