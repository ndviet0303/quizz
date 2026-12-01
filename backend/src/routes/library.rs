use std::collections::HashMap;

use axum::{Json, Router, extract::State, routing::get};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    AppState,
    auth::extractor::MaybeUser,
    domain::{
        freemium::{entitled, entitled_in, preview_len, unlocked_ids},
        generator::template_pool,
    },
    error::{AppError, AppResult},
    extract::{ApiPath, ApiQuery},
    models::{ExamRule, LibraryTemplate, LibraryTemplateDetail, PublicQuestion, Question},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/library/templates", get(list))
        .route("/api/library/templates/{id}", get(detail))
}

#[derive(Deserialize)]
pub struct SearchQuery {
    pub q: Option<String>,
}

/// `%term%` for an ILIKE with the user's wildcards escaped; `None` for blank input.
pub fn like_pattern(q: Option<&str>) -> Option<String> {
    let term = q?.trim();
    if term.is_empty() {
        return None;
    }
    let escaped = term
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    Some(format!("%{escaped}%"))
}

#[derive(FromRow)]
struct Row {
    id: Uuid,
    name: String,
    description: Option<String>,
    pricing: String,
    author_name: String,
    subject_name: String,
    school: Option<String>,
    bank_title: String,
    published_at: Option<DateTime<Utc>>,
    user_id: Uuid,
    bank_id: Uuid,
    #[sqlx(json)]
    rules: Vec<ExamRule>,
}

const SELECT: &str = "select t.id, t.name, t.description, t.pricing, u.display_name as author_name, \
    s.name as subject_name, t.school, b.title as bank_title, t.published_at, t.user_id, t.bank_id, t.rules \
    from exam_templates t join users u on u.id = t.user_id \
    join question_banks b on b.id = t.bank_id join subjects s on s.id = b.subject_id";

/// Builds the public view of a row plus the questions the viewer may see (pool or preview).
async fn present<'a>(
    state: &AppState,
    viewer: Option<Uuid>,
    row: Row,
    questions: &'a [Question],
) -> AppResult<(LibraryTemplate, Vec<&'a Question>)> {
    let pool: Vec<&Question> = template_pool(questions, &row.rules);
    let can_see_all = entitled(
        &state.pool,
        viewer,
        row.user_id,
        &row.pricing,
        "template",
        row.id,
    )
    .await?;
    let preview_count = preview_len(pool.len());
    let visible = if can_see_all {
        pool.clone()
    } else {
        pool[..preview_count].to_vec()
    };
    Ok((
        LibraryTemplate {
            id: row.id,
            name: row.name,
            description: row.description,
            pricing: row.pricing,
            author_name: row.author_name,
            subject_name: row.subject_name,
            school: row.school,
            bank_title: row.bank_title,
            published_at: row.published_at,
            pool_count: pool.len(),
            preview_count,
            entitled: can_see_all,
        },
        visible,
    ))
}

/// The question columns `template_pool` filters and orders on; nothing else is loaded for the list.
#[derive(FromRow)]
struct PoolQuestion {
    id: Uuid,
    bank_id: Uuid,
    r#type: String,
    chapter: Option<String>,
    difficulty: String,
    position: i32,
}

impl From<PoolQuestion> for Question {
    fn from(p: PoolQuestion) -> Self {
        Question {
            id: p.id,
            bank_id: p.bank_id,
            r#type: p.r#type,
            question_type: String::new(),
            difficulty: p.difficulty,
            chapter: p.chapter,
            question: String::new(),
            image_url: None,
            choices: None,
            answer: serde_json::Value::Null,
            explanation: None,
            position: p.position,
        }
    }
}

async fn list(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    ApiQuery(q): ApiQuery<SearchQuery>,
) -> AppResult<Json<Vec<LibraryTemplate>>> {
    let rows = sqlx::query_as::<_, Row>(&format!(
        "{SELECT} where t.is_public and ($1::text is null or t.name ilike $1 \
         or b.title ilike $1 or s.name ilike $1 or t.school ilike $1) order by t.published_at desc nulls last, t.id \
         limit 200"
    ))
    .bind(like_pattern(q.q.as_deref()))
    .fetch_all(&state.pool)
    .await?;

    // one slim question query for all banks involved
    let bank_ids: Vec<Uuid> = rows.iter().map(|r| r.bank_id).collect();
    let mut by_bank: HashMap<Uuid, Vec<Question>> = HashMap::new();
    for question in sqlx::query_as::<_, PoolQuestion>(
        "select id, bank_id, type, chapter, difficulty, position from questions \
         where bank_id = any($1) order by position, id",
    )
    .bind(&bank_ids)
    .fetch_all(&state.pool)
    .await?
    {
        by_bank
            .entry(question.bank_id)
            .or_default()
            .push(question.into());
    }

    let viewer = user.map(|u| u.id);
    let template_ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let unlocked = unlocked_ids(&state.pool, viewer, "template", &template_ids).await?;
    let out = rows
        .into_iter()
        .map(|row| {
            let questions = by_bank.get(&row.bank_id).map_or(&[][..], Vec::as_slice);
            let pool_count = template_pool(questions, &row.rules).len();
            LibraryTemplate {
                pool_count,
                preview_count: preview_len(pool_count),
                entitled: entitled_in(&unlocked, viewer, row.user_id, &row.pricing, row.id),
                id: row.id,
                name: row.name,
                description: row.description,
                pricing: row.pricing,
                author_name: row.author_name,
                subject_name: row.subject_name,
                school: row.school,
                bank_title: row.bank_title,
                published_at: row.published_at,
            }
        })
        .collect();
    Ok(Json(out))
}

async fn detail(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<Json<LibraryTemplateDetail>> {
    let viewer = user.map(|u| u.id);
    let row = sqlx::query_as::<_, Row>(&format!(
        "{SELECT} where t.id = $1 and (t.is_public or t.user_id = $2)"
    ))
    .bind(id)
    .bind(viewer)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(AppError::not_found)?;
    let questions = super::bank_questions(&state.pool, row.bank_id).await?;
    let (template, visible) = present(&state, viewer, row, &questions).await?;
    Ok(Json(LibraryTemplateDetail {
        template,
        questions: visible.into_iter().map(PublicQuestion::from).collect(),
    }))
}
