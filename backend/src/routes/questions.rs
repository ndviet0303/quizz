use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, patch, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use super::owned_bank;
use crate::{
    AppState,
    auth::extractor::AuthUser,
    error::{AppError, AppResult},
    extract::{ApiJson, ApiPath},
    models::Question,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/banks/{id}/questions", post(create))
        .route("/api/questions/{id}", patch(update).delete(remove))
        .route("/api/banks/{id}/mistakes", get(mistakes))
}

const INPUT_FIELDS: [&str; 9] = [
    "type",
    "question_type",
    "difficulty",
    "chapter",
    "question",
    "image_url",
    "choices",
    "answer",
    "explanation",
];

/// Create/patch payload; also what the importers build before inserting.
#[derive(Debug, Clone, Deserialize)]
pub struct QuestionInput {
    #[serde(rename = "type")]
    pub r#type: Option<String>,
    pub question_type: String,
    pub difficulty: Option<String>,
    pub chapter: Option<String>,
    pub question: String,
    pub image_url: Option<String>,
    pub choices: Option<Vec<String>>,
    pub answer: Value,
    pub explanation: Option<String>,
}

fn blank_to_none(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// Relative path starting with a single `/`, or an http(s) URL; no whitespace.
pub fn valid_image_url(url: &str) -> bool {
    if url.chars().any(|c| c.is_whitespace() || c == '\\') {
        return false;
    }
    (url.starts_with('/') && !url.starts_with("//"))
        || url.strip_prefix("http://").is_some_and(|r| !r.is_empty())
        || url.strip_prefix("https://").is_some_and(|r| !r.is_empty())
}

fn as_text(v: &Value) -> Option<String> {
    v.as_str()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

impl QuestionInput {
    /// Checks every type-specific rule and returns the normalised input.
    pub fn validate(self) -> AppResult<Self> {
        self.normalize(false)
    }

    /// Import path: still requires question text and a valid image URL, but keeps questions whose
    /// choices/answer are incomplete (e.g. OCR gaps in a source file) instead of rejecting the file.
    pub fn validate_lenient(self) -> AppResult<Self> {
        self.normalize(true)
    }

    fn normalize(mut self, lenient: bool) -> AppResult<Self> {
        self.question = self.question.trim().to_string();
        if self.question.is_empty() {
            return Err(AppError::validation("Vui lòng nhập nội dung câu hỏi."));
        }
        self.r#type = Some(blank_to_none(self.r#type).unwrap_or_else(|| "default".into()));
        self.difficulty = Some(blank_to_none(self.difficulty).unwrap_or_else(|| "1".into()));
        self.chapter = blank_to_none(self.chapter);
        self.explanation = blank_to_none(self.explanation);
        self.image_url = blank_to_none(self.image_url);
        if let Some(url) = &self.image_url
            && !valid_image_url(url)
        {
            return Err(AppError::validation(
                "Link ảnh không hợp lệ. Vui lòng nhập đường dẫn tương đối bắt đầu bằng / hoặc URL http(s):// hợp lệ.",
            ));
        }

        match self.question_type.as_str() {
            "single" | "multiple" => {
                let choices: Vec<String> = self
                    .choices
                    .take()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|c| c.trim().to_string())
                    .filter(|c| !c.is_empty())
                    .collect();
                if !lenient && choices.len() < 2 {
                    return Err(AppError::validation("Vui lòng nhập ít nhất hai lựa chọn."));
                }
                let not_listed =
                    || AppError::validation("Đáp án đúng phải nằm trong danh sách lựa chọn.");
                if self.question_type == "single" {
                    let answer = match as_text(&self.answer) {
                        Some(a) => a,
                        None if lenient => String::new(),
                        None => return Err(not_listed()),
                    };
                    if !lenient && !choices.contains(&answer) {
                        return Err(not_listed());
                    }
                    self.answer = Value::String(answer);
                } else {
                    let items: Vec<Value> = match &self.answer {
                        Value::Array(a) => a.clone(),
                        Value::String(_) if lenient => vec![self.answer.clone()],
                        _ => Vec::new(),
                    };
                    if !lenient && items.is_empty() {
                        return Err(AppError::validation(
                            "Vui lòng chọn ít nhất một đáp án đúng.",
                        ));
                    }
                    let mut answers = Vec::new();
                    for item in &items {
                        let Some(a) = as_text(item) else {
                            if lenient {
                                continue;
                            }
                            return Err(not_listed());
                        };
                        if !lenient && !choices.contains(&a) {
                            return Err(not_listed());
                        }
                        if !answers.contains(&a) {
                            answers.push(a);
                        }
                    }
                    self.answer = json!(answers);
                }
                self.choices = (!choices.is_empty()).then_some(choices);
            }
            "fill_in_blank" => {
                let missing = || AppError::validation("Vui lòng nhập đáp án đúng.");
                self.choices = None;
                self.answer = match &self.answer {
                    Value::String(_) => Value::String(as_text(&self.answer).ok_or_else(missing)?),
                    Value::Array(items) => {
                        let variants: Vec<String> = items.iter().filter_map(as_text).collect();
                        if variants.is_empty() {
                            return Err(missing());
                        }
                        json!(variants)
                    }
                    _ => return Err(missing()),
                };
            }
            _ => return Err(AppError::validation("Hình thức câu hỏi không hợp lệ.")),
        }
        Ok(self)
    }
}

async fn create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(bank_id): ApiPath<Uuid>,
    ApiJson(input): ApiJson<QuestionInput>,
) -> AppResult<(StatusCode, Json<Question>)> {
    owned_bank(&state.pool, user.id, bank_id).await?;
    let q = input.validate()?;
    let question = sqlx::query_as::<_, Question>(
        "insert into questions (bank_id, user_id, type, question_type, difficulty, chapter, question, \
         image_url, choices, answer, explanation, position) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, \
                 (select coalesce(max(position), 0) + 1 from questions where bank_id = $1)) \
         returning *",
    )
    .bind(bank_id)
    .bind(user.id)
    .bind(q.r#type)
    .bind(q.question_type)
    .bind(q.difficulty)
    .bind(q.chapter)
    .bind(q.question)
    .bind(q.image_url)
    .bind(q.choices.map(sqlx::types::Json))
    .bind(q.answer)
    .bind(q.explanation)
    .fetch_one(&state.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(question)))
}

async fn owned_question(state: &AppState, user_id: Uuid, id: Uuid) -> AppResult<Question> {
    sqlx::query_as::<_, Question>("select * from questions where id = $1 and user_id = $2")
        .bind(id)
        .bind(user_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(AppError::not_found)
}

/// Merges the patch over the stored question and re-validates the whole thing.
async fn update(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(patch): ApiJson<Map<String, Value>>,
) -> AppResult<Json<Question>> {
    let current = owned_question(&state, user.id, id).await?;
    let mut merged = json!({
        "type": current.r#type,
        "question_type": current.question_type,
        "difficulty": current.difficulty,
        "chapter": current.chapter,
        "question": current.question,
        "image_url": current.image_url,
        "choices": current.choices,
        "answer": current.answer,
        "explanation": current.explanation,
    });
    for (k, v) in patch {
        if INPUT_FIELDS.contains(&k.as_str()) {
            merged[k] = v;
        }
    }
    let q = serde_json::from_value::<QuestionInput>(merged)
        .map_err(|_| AppError::validation("Dữ liệu gửi lên không hợp lệ."))?
        .validate()?;
    let question = sqlx::query_as::<_, Question>(
        "update questions set type = $2, question_type = $3, difficulty = $4, chapter = $5, question = $6, \
         image_url = $7, choices = $8, answer = $9, explanation = $10 where id = $1 returning *",
    )
    .bind(id)
    .bind(q.r#type)
    .bind(q.question_type)
    .bind(q.difficulty)
    .bind(q.chapter)
    .bind(q.question)
    .bind(q.image_url)
    .bind(q.choices.map(sqlx::types::Json))
    .bind(q.answer)
    .bind(q.explanation)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(question))
}

async fn remove(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<StatusCode> {
    let r = sqlx::query("delete from questions where id = $1 and user_id = $2")
        .bind(id)
        .bind(user.id)
        .execute(&state.pool)
        .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, sqlx::FromRow, Serialize)]
struct MistakeRow {
    question_id: Uuid,
    question: String,
    chapter: Option<String>,
    difficulty: String,
    attempts: i32,
    wrong_count: i32,
    is_flagged: bool,
}

async fn mistakes(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(bank_id): ApiPath<Uuid>,
) -> AppResult<Json<Vec<MistakeRow>>> {
    owned_bank(&state.pool, user.id, bank_id).await?;
    let rows = sqlx::query_as::<_, MistakeRow>(
        "select q.id as question_id, q.question, q.chapter, q.difficulty, s.attempts, s.wrong_count, s.is_flagged \
         from question_stats s join questions q on q.id = s.question_id \
         where s.user_id = $1 and s.bank_id = $2 and (s.wrong_count > 0 or s.is_flagged) \
         order by s.wrong_count desc, s.attempts desc, q.position, q.id",
    )
    .bind(user.id)
    .bind(bank_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows))
}

#[cfg(test)]
mod tests {
    use super::valid_image_url;

    #[test]
    fn image_urls() {
        for ok in ["/img/a.png", "http://x.io/a.png", "https://x.io/a.png"] {
            assert!(valid_image_url(ok), "{ok}");
        }
        for bad in [
            "//evil.example/x.png",
            "ftp://x",
            "http://",
            "a b",
            "relative.png",
        ] {
            assert!(!valid_image_url(bad), "{bad}");
        }
    }
}
