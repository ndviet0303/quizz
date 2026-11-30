use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, patch},
};
use serde::Deserialize;
use uuid::Uuid;

use super::{bank_detail, owned_bank};
use crate::{
    AppState,
    auth::extractor::AuthUser,
    error::{AppError, AppResult},
    extract::{ApiJson, ApiPath, ApiQuery},
    models::{BankDetail, BankSummary},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/banks", get(list).post(create))
        .route("/api/banks/{id}", patch(update).get(detail).delete(remove))
}

const SUMMARY_SELECT: &str = "select b.id, b.subject_id, b.title, b.description, b.version, b.author, \
     (select count(*) from questions q where q.bank_id = b.id) as question_count, \
     (select count(*) from exam_templates t where t.bank_id = b.id) as template_count, \
     b.updated_at from question_banks b where b.user_id = $1";

#[derive(Deserialize)]
struct ListQuery {
    subject_id: Option<Uuid>,
}

#[derive(Deserialize)]
struct CreateBody {
    subject_id: Uuid,
    title: String,
    description: Option<String>,
}

#[derive(Deserialize)]
struct PatchBody {
    title: Option<String>,
    description: Option<String>,
    version: Option<String>,
    author: Option<String>,
}

fn clean_title(title: &str) -> AppResult<String> {
    let t = title.trim();
    if !(1..=200).contains(&t.chars().count()) {
        return Err(AppError::validation("Tên ngân hàng từ 1 đến 200 ký tự."));
    }
    Ok(t.to_string())
}

/// Blank optional text is stored as NULL.
fn blank_to_none(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

async fn summary(state: &AppState, user_id: Uuid, id: Uuid) -> AppResult<BankSummary> {
    sqlx::query_as::<_, BankSummary>(&format!("{SUMMARY_SELECT} and b.id = $2"))
        .bind(user_id)
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(AppError::not_found)
}

async fn list(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiQuery(q): ApiQuery<ListQuery>,
) -> AppResult<Json<Vec<BankSummary>>> {
    if let Some(subject_id) = q.subject_id {
        let owned: bool = sqlx::query_scalar(
            "select exists(select 1 from subjects where id = $1 and user_id = $2)",
        )
        .bind(subject_id)
        .bind(user.id)
        .fetch_one(&state.pool)
        .await?;
        if !owned {
            return Err(AppError::not_found());
        }
    }
    let rows = sqlx::query_as::<_, BankSummary>(&format!(
        "{SUMMARY_SELECT} and ($2::uuid is null or b.subject_id = $2) order by b.created_at, b.id"
    ))
    .bind(user.id)
    .bind(q.subject_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows))
}

async fn create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiJson(body): ApiJson<CreateBody>,
) -> AppResult<(StatusCode, Json<BankSummary>)> {
    let title = clean_title(&body.title)?;
    let owned: bool =
        sqlx::query_scalar("select exists(select 1 from subjects where id = $1 and user_id = $2)")
            .bind(body.subject_id)
            .bind(user.id)
            .fetch_one(&state.pool)
            .await?;
    if !owned {
        return Err(AppError::not_found());
    }
    let id: Uuid = sqlx::query_scalar(
        "insert into question_banks (user_id, subject_id, title, description) \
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
        Json(summary(&state, user.id, id).await?),
    ))
}

async fn detail(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<Json<BankDetail>> {
    let bank = owned_bank(&state.pool, user.id, id).await?;
    Ok(Json(bank_detail(&state.pool, bank).await?))
}

async fn update(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<PatchBody>,
) -> AppResult<Json<BankSummary>> {
    let bank = owned_bank(&state.pool, user.id, id).await?;
    let title = match &body.title {
        Some(t) => clean_title(t)?,
        None => bank.title,
    };
    let version = match body.version.as_deref().map(str::trim) {
        Some("") => return Err(AppError::validation("Phiên bản không được để trống.")),
        Some(v) => v.to_string(),
        None => bank.version,
    };
    let description = if body.description.is_some() {
        blank_to_none(body.description)
    } else {
        bank.description
    };
    let author = if body.author.is_some() {
        blank_to_none(body.author)
    } else {
        bank.author
    };
    sqlx::query(
        "update question_banks set title = $2, description = $3, version = $4, author = $5 where id = $1",
    )
    .bind(id)
    .bind(title)
    .bind(description)
    .bind(version)
    .bind(author)
    .execute(&state.pool)
    .await?;
    Ok(Json(summary(&state, user.id, id).await?))
}

async fn remove(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<StatusCode> {
    let mut tx = state.pool.begin().await?;
    let unlocked: bool = sqlx::query_scalar(
        "select exists(select 1 from template_unlocks tu join exam_templates t on t.id = tu.item_id \
         where tu.item_type = 'template' and t.bank_id = $1)",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if unlocked {
        return Err(AppError::conflict(
            "Không thể xóa ngân hàng có mẫu đề đã có người mở khóa.",
        ));
    }
    let r = sqlx::query("delete from question_banks where id = $1 and user_id = $2")
        .bind(id)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::not_found());
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
