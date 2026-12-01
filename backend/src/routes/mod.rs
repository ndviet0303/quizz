pub mod banks;
pub mod cards;
pub mod decks;
pub mod documents;
pub mod import_export;
pub mod library;
pub mod notes;
pub mod orders;
pub mod questions;
pub mod sessions;
pub mod subjects;
pub mod templates;

use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    domain::generator::pool_count,
    error::{AppError, AppResult},
    models::{BankDetail, Question, QuestionBank, Template},
};

const MAX_SCHOOL_CHARS: usize = 100;

/// The school tag as stored: trimmed, blank meaning "no school".
pub fn clean_school(raw: Option<String>) -> AppResult<Option<String>> {
    let school = raw.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if school
        .as_ref()
        .is_some_and(|s| s.chars().count() > MAX_SCHOOL_CHARS)
    {
        return Err(AppError::validation("Tên trường tối đa 100 ký tự."));
    }
    Ok(school)
}

/// The caller's bank, or 404 (foreign banks are indistinguishable from missing ones).
pub async fn owned_bank(pool: &PgPool, user_id: Uuid, id: Uuid) -> AppResult<QuestionBank> {
    sqlx::query_as::<_, QuestionBank>("select * from question_banks where id = $1 and user_id = $2")
        .bind(id)
        .bind(user_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(AppError::not_found)
}

/// Bank questions in display order.
pub async fn bank_questions(pool: &PgPool, bank_id: Uuid) -> AppResult<Vec<Question>> {
    Ok(sqlx::query_as::<_, Question>(
        "select * from questions where bank_id = $1 order by position, id",
    )
    .bind(bank_id)
    .fetch_all(pool)
    .await?)
}

pub fn with_pool(mut template: Template, questions: &[Question]) -> Template {
    template.pool_count = pool_count(questions, &template.rules);
    template
}

pub async fn bank_templates(
    pool: &PgPool,
    bank_id: Uuid,
    questions: &[Question],
) -> AppResult<Vec<Template>> {
    let rows = sqlx::query_as::<_, Template>(
        "select * from exam_templates where bank_id = $1 order by created_at, id",
    )
    .bind(bank_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|t| with_pool(t, questions)).collect())
}

pub async fn bank_detail(pool: &PgPool, bank: QuestionBank) -> AppResult<BankDetail> {
    let subject_name: String = sqlx::query_scalar("select name from subjects where id = $1")
        .bind(bank.subject_id)
        .fetch_one(pool)
        .await?;
    let questions = bank_questions(pool, bank.id).await?;
    let templates = bank_templates(pool, bank.id, &questions).await?;
    Ok(BankDetail {
        id: bank.id,
        subject_id: bank.subject_id,
        subject_name,
        title: bank.title,
        description: bank.description,
        version: bank.version,
        author: bank.author,
        templates,
        questions,
        created_at: bank.created_at,
        updated_at: bank.updated_at,
    })
}
