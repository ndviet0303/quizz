use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{patch, post},
};
use serde::Deserialize;
use uuid::Uuid;

use super::{bank_questions, clean_school, owned_bank, with_pool};
use crate::{
    AppState,
    auth::extractor::AuthUser,
    error::{AppError, AppResult},
    extract::{ApiJson, ApiPath, double_option},
    models::{ExamRule, Template},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/banks/{id}/templates", post(create))
        .route("/api/templates/{id}", patch(update).delete(remove))
}

fn default_true() -> bool {
    true
}

fn default_mode() -> String {
    "practice".into()
}

#[derive(Deserialize)]
struct CreateBody {
    name: String,
    description: Option<String>,
    #[serde(default = "default_mode")]
    mode: String,
    time_limit_seconds: Option<i32>,
    #[serde(default = "default_true")]
    shuffle_questions: bool,
    #[serde(default = "default_true")]
    shuffle_answers: bool,
    rules: Vec<ExamRule>,
}

#[derive(Deserialize)]
struct PatchBody {
    name: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    description: Option<Option<String>>,
    mode: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    time_limit_seconds: Option<Option<i32>>,
    shuffle_questions: Option<bool>,
    shuffle_answers: Option<bool>,
    rules: Option<Vec<ExamRule>>,
    is_public: Option<bool>,
    pricing: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    school: Option<Option<String>>,
}

fn clean_rules(rules: Vec<ExamRule>) -> AppResult<Vec<ExamRule>> {
    if rules.is_empty() {
        return Err(AppError::validation("Cần ít nhất một quy tắc lấy câu hỏi."));
    }
    if rules.len() > 50 {
        return Err(AppError::validation("Tối đa 50 quy tắc mỗi mẫu đề."));
    }
    rules
        .into_iter()
        .map(|r| {
            if r.count < 1 {
                return Err(AppError::validation(
                    "Số câu của mỗi quy tắc phải lớn hơn 0.",
                ));
            }
            let norm =
                |s: Option<String>| s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
            Ok(ExamRule {
                r#type: if r.r#type.trim().is_empty() {
                    "default".into()
                } else {
                    r.r#type.trim().to_string()
                },
                count: r.count,
                chapter: norm(r.chapter),
                difficulty: norm(r.difficulty),
            })
        })
        .collect()
}

fn clean_fields(name: &str, mode: &str, time_limit: Option<i32>) -> AppResult<String> {
    let name = name.trim();
    if !(1..=120).contains(&name.chars().count()) {
        return Err(AppError::validation("Tên mẫu đề từ 1 đến 120 ký tự."));
    }
    if mode != "practice" && mode != "exam" {
        return Err(AppError::validation("Chế độ làm bài không hợp lệ."));
    }
    if time_limit.is_some_and(|t| t < 1) {
        return Err(AppError::validation("Giới hạn thời gian phải lớn hơn 0."));
    }
    Ok(name.to_string())
}

async fn create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(bank_id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<CreateBody>,
) -> AppResult<(StatusCode, Json<Template>)> {
    owned_bank(&state.pool, user.id, bank_id).await?;
    let name = clean_fields(&body.name, &body.mode, body.time_limit_seconds)?;
    let rules = clean_rules(body.rules)?;
    let template = sqlx::query_as::<_, Template>(
        "insert into exam_templates \
         (bank_id, user_id, name, description, mode, time_limit_seconds, shuffle_questions, shuffle_answers, rules) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9) returning *",
    )
    .bind(bank_id)
    .bind(user.id)
    .bind(name)
    .bind(body.description.map(|d| d.trim().to_string()).filter(|d| !d.is_empty()))
    .bind(body.mode)
    .bind(body.time_limit_seconds)
    .bind(body.shuffle_questions)
    .bind(body.shuffle_answers)
    .bind(sqlx::types::Json(rules))
    .fetch_one(&state.pool)
    .await?;
    let questions = bank_questions(&state.pool, bank_id).await?;
    Ok((StatusCode::CREATED, Json(with_pool(template, &questions))))
}

async fn owned_template(state: &AppState, user_id: Uuid, id: Uuid) -> AppResult<Template> {
    sqlx::query_as::<_, Template>("select * from exam_templates where id = $1 and user_id = $2")
        .bind(id)
        .bind(user_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(AppError::not_found)
}

async fn update(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<PatchBody>,
) -> AppResult<Json<Template>> {
    let current = owned_template(&state, user.id, id).await?;

    let description = match body.description {
        Some(d) => d.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
        None => current.description,
    };
    let mode = body.mode.unwrap_or(current.mode);
    let time_limit = body
        .time_limit_seconds
        .unwrap_or(current.time_limit_seconds);
    let name = clean_fields(
        body.name.as_deref().unwrap_or(&current.name),
        &mode,
        time_limit,
    )?;
    let rules = match body.rules {
        Some(r) => clean_rules(r)?,
        None => current.rules,
    };
    let pricing = body.pricing.unwrap_or(current.pricing);
    if pricing != "free" && pricing != "freemium" {
        return Err(AppError::validation("Hình thức giá không hợp lệ."));
    }
    let school = match body.school {
        Some(s) => clean_school(s)?,
        None => current.school,
    };
    let is_public = body.is_public.unwrap_or(current.is_public);
    // published_at is set the first time a template goes public and kept afterwards
    let publish_now = is_public && current.published_at.is_none();

    let template = sqlx::query_as::<_, Template>(
        "update exam_templates set name = $2, description = $3, mode = $4, time_limit_seconds = $5, \
         shuffle_questions = $6, shuffle_answers = $7, rules = $8, is_public = $9, pricing = $10, \
         published_at = case when $11 then now() else published_at end, school = $12 \
         where id = $1 returning *",
    )
    .bind(id)
    .bind(name)
    .bind(description)
    .bind(mode)
    .bind(time_limit)
    .bind(body.shuffle_questions.unwrap_or(current.shuffle_questions))
    .bind(body.shuffle_answers.unwrap_or(current.shuffle_answers))
    .bind(sqlx::types::Json(rules))
    .bind(is_public)
    .bind(pricing)
    .bind(publish_now)
    .bind(school)
    .fetch_one(&state.pool)
    .await?;
    let questions = bank_questions(&state.pool, template.bank_id).await?;
    Ok(Json(with_pool(template, &questions)))
}

async fn remove(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<StatusCode> {
    owned_template(&state, user.id, id).await?;
    let unlocked: bool = sqlx::query_scalar(
        "select exists(select 1 from template_unlocks where item_type = 'template' and item_id = $1)",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    if unlocked {
        return Err(AppError::conflict(
            "Không thể xóa mẫu đề đã có người mở khóa. Hãy chuyển mẫu đề về riêng tư.",
        ));
    }
    sqlx::query("delete from exam_templates where id = $1")
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
