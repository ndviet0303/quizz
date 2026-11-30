use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, put},
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    AppState,
    auth::extractor::AuthUser,
    error::{AppError, AppResult},
    extract::{ApiJson, ApiPath, ApiQuery},
    models::FeynmanNote,
};

const MAX_CHARS: usize = 4000;
const MSG_TOO_LONG: &str = "Ghi chú tối đa 4.000 ký tự.";
const MSG_TARGET_TYPE: &str = "Loại ghi chú không hợp lệ.";
const MSG_TARGET_IDS: &str = "Danh sách mã đích không hợp lệ.";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/notes", get(list))
        .route("/api/notes/{target_type}/{target_id}", put(upsert))
}

fn check_type(t: &str) -> AppResult<()> {
    if t == "question" || t == "card" {
        Ok(())
    } else {
        Err(AppError::validation(MSG_TARGET_TYPE))
    }
}

#[derive(Deserialize)]
struct ListQuery {
    target_type: Option<String>,
    /// Comma-separated UUIDs.
    target_ids: Option<String>,
}

async fn list(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiQuery(q): ApiQuery<ListQuery>,
) -> AppResult<Json<Vec<FeynmanNote>>> {
    if let Some(t) = &q.target_type {
        check_type(t)?;
    }
    let ids: Option<Vec<Uuid>> = q
        .target_ids
        .as_deref()
        .map(|raw| {
            raw.split(',')
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.trim().parse::<Uuid>())
                .collect::<Result<_, _>>()
        })
        .transpose()
        .map_err(|_| AppError::validation(MSG_TARGET_IDS))?;
    Ok(Json(
        sqlx::query_as::<_, FeynmanNote>(
            "select target_type, target_id, content, updated_at from feynman_notes \
             where user_id = $1 and ($2::text is null or target_type = $2) \
             and ($3::uuid[] is null or target_id = any($3)) order by updated_at desc, target_id",
        )
        .bind(user.id)
        .bind(q.target_type)
        .bind(ids)
        .fetch_all(&state.pool)
        .await?,
    ))
}

#[derive(Deserialize)]
struct PutBody {
    content: String,
}

async fn upsert(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath((target_type, target_id)): ApiPath<(String, Uuid)>,
    ApiJson(body): ApiJson<PutBody>,
) -> AppResult<Response> {
    check_type(&target_type)?;
    let content = body.content.trim();
    if content.chars().count() > MAX_CHARS {
        return Err(AppError::validation(MSG_TOO_LONG));
    }
    if content.is_empty() {
        sqlx::query(
            "delete from feynman_notes where user_id = $1 and target_type = $2 and target_id = $3",
        )
        .bind(user.id)
        .bind(&target_type)
        .bind(target_id)
        .execute(&state.pool)
        .await?;
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let note = sqlx::query_as::<_, FeynmanNote>(
        "insert into feynman_notes (user_id, target_type, target_id, content) values ($1, $2, $3, $4) \
         on conflict (user_id, target_type, target_id) do update set content = excluded.content \
         returning target_type, target_id, content, updated_at",
    )
    .bind(user.id)
    .bind(&target_type)
    .bind(target_id)
    .bind(content)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(note).into_response())
}
