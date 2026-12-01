//! Row structs (one per table) and the response DTOs named in design D4.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use std::collections::HashMap;
use uuid::Uuid;

// ---------- users ----------

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct User {
    pub id: Uuid,
    pub email: String,
    #[serde(skip)]
    pub password_hash: String,
    pub display_name: String,
    pub created_at: DateTime<Utc>,
    #[serde(skip)]
    pub updated_at: DateTime<Utc>,
}

// ---------- subjects / banks ----------

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Subject {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub slug: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct SubjectSummary {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub bank_count: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct QuestionBank {
    pub id: Uuid,
    pub user_id: Uuid,
    pub subject_id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub version: String,
    pub author: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct BankSummary {
    pub id: Uuid,
    pub subject_id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub version: String,
    pub author: Option<String>,
    pub question_count: i64,
    pub template_count: i64,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BankDetail {
    pub id: Uuid,
    pub subject_id: Uuid,
    pub subject_name: String,
    pub title: String,
    pub description: Option<String>,
    pub version: String,
    pub author: Option<String>,
    pub templates: Vec<Template>,
    pub questions: Vec<Question>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

// ---------- questions ----------

/// A question as stored in `questions` and in session snapshots (includes the answer).
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Question {
    pub id: Uuid,
    pub bank_id: Uuid,
    #[serde(rename = "type")]
    #[sqlx(rename = "type")]
    pub r#type: String,
    pub question_type: String,
    pub difficulty: String,
    pub chapter: Option<String>,
    pub question: String,
    pub image_url: Option<String>,
    #[sqlx(json(nullable))]
    pub choices: Option<Vec<String>>,
    /// string for `single` / `fill_in_blank`, array of strings for `multiple` or fill-in variants.
    pub answer: Value,
    pub explanation: Option<String>,
    pub position: i32,
}

// ---------- templates ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamRule {
    #[serde(rename = "type")]
    pub r#type: String,
    pub count: i64,
    pub chapter: Option<String>,
    pub difficulty: Option<String>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Template {
    pub id: Uuid,
    pub bank_id: Uuid,
    #[serde(skip)]
    pub user_id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub mode: String,
    pub time_limit_seconds: Option<i32>,
    pub shuffle_questions: bool,
    pub shuffle_answers: bool,
    #[sqlx(json)]
    pub rules: Vec<ExamRule>,
    pub is_public: bool,
    pub pricing: String,
    pub school: Option<String>,
    pub published_at: Option<DateTime<Utc>>,
    /// Filled in by the route after loading the bank's questions.
    #[sqlx(skip)]
    pub pool_count: usize,
}

// ---------- sessions ----------

#[derive(Debug, Clone, FromRow)]
pub struct ExamSession {
    pub id: Uuid,
    pub bank_id: Uuid,
    pub template_id: Option<Uuid>,
    pub user_id: Uuid,
    pub mode: String,
    pub status: String,
    pub time_limit_seconds: Option<i32>,
    pub elapsed_seconds: i32,
    pub started_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    #[sqlx(json)]
    pub questions_snapshot: Vec<Question>,
    #[sqlx(json)]
    pub user_answers: HashMap<String, Value>,
    pub score: Option<f64>,
    pub correct_count: i32,
    pub wrong_count: i32,
    pub unattempted_count: i32,
    pub source: String,
    pub template_name: Option<String>,
    pub bank_title: Option<String>,
    #[sqlx(json)]
    pub flagged_question_ids: Vec<String>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct SessionSummary {
    pub id: Uuid,
    pub bank_id: Uuid,
    pub bank_title: Option<String>,
    pub template_name: Option<String>,
    pub mode: String,
    pub source: String,
    pub status: String,
    pub time_limit_seconds: Option<i32>,
    pub elapsed_seconds: i32,
    pub question_count: i64,
    pub attempted_count: i64,
    pub score: Option<f64>,
    pub correct_count: i32,
    pub wrong_count: i32,
    pub unattempted_count: i32,
    pub started_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SessionDetail {
    #[serde(flatten)]
    pub summary: SessionSummary,
    pub questions: Vec<Question>,
    pub user_answers: HashMap<String, Value>,
    pub flagged_question_ids: Vec<String>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct QuestionStat {
    pub user_id: Uuid,
    pub bank_id: Uuid,
    pub question_id: Uuid,
    pub attempts: i32,
    pub wrong_count: i32,
    pub is_flagged: bool,
    pub last_attempted_at: Option<DateTime<Utc>>,
}

// ---------- flashcards ----------

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct FlashcardDeck {
    pub id: Uuid,
    pub user_id: Uuid,
    pub subject_id: Option<Uuid>,
    pub title: String,
    pub description: Option<String>,
    pub version: String,
    pub visibility: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct DeckSummary {
    pub id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub subject_id: Option<Uuid>,
    pub visibility: String,
    pub is_owner: bool,
    pub card_count: i64,
    pub due_count: i64,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Flashcard {
    pub id: Uuid,
    pub front: Value,
    pub back: Value,
    pub tags: Vec<String>,
    pub position: i32,
}

#[derive(Debug, Clone, FromRow)]
pub struct CardProgress {
    pub user_id: Uuid,
    pub card_id: Uuid,
    pub deck_id: Uuid,
    pub ease_factor: f64,
    pub interval_days: i32,
    pub repetitions: i32,
    pub lapses: i32,
    pub next_review_at: DateTime<Utc>,
    pub last_reviewed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CardProgressOut {
    pub ease_factor: f64,
    pub interval_days: i32,
    pub repetitions: i32,
    pub lapses: i32,
    pub next_review_at: DateTime<Utc>,
    pub last_reviewed_at: Option<DateTime<Utc>>,
    #[serde(rename = "box")]
    pub box_: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeckDetail {
    #[serde(flatten)]
    pub summary: DeckSummary,
    pub cards: Vec<Flashcard>,
    pub progress: HashMap<Uuid, CardProgressOut>,
    pub box_counts: HashMap<String, i64>,
}

// ---------- notes ----------

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct FeynmanNote {
    pub target_type: String,
    pub target_id: Uuid,
    pub content: String,
    pub updated_at: DateTime<Utc>,
}

// ---------- documents ----------

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct StudyDocument {
    pub id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub content_md: String,
    pub template_id: Option<Uuid>,
    pub is_public: bool,
    pub pricing: String,
    pub school: Option<String>,
    pub published_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

// ---------- library ----------

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct LibraryTemplate {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub pricing: String,
    pub author_name: String,
    pub subject_name: String,
    pub school: Option<String>,
    pub bank_title: String,
    pub published_at: Option<DateTime<Utc>>,
    #[sqlx(skip)]
    pub pool_count: usize,
    #[sqlx(skip)]
    pub preview_count: usize,
    #[sqlx(skip)]
    pub entitled: bool,
}

/// Question as shown in the public library: never carries `answer` or `explanation`.
#[derive(Debug, Clone, Serialize)]
pub struct PublicQuestion {
    pub id: Uuid,
    pub question_type: String,
    pub chapter: Option<String>,
    pub difficulty: String,
    pub question: String,
    pub image_url: Option<String>,
    pub choices: Option<Vec<String>>,
}

impl From<&Question> for PublicQuestion {
    fn from(q: &Question) -> Self {
        Self {
            id: q.id,
            question_type: q.question_type.clone(),
            chapter: q.chapter.clone(),
            difficulty: q.difficulty.clone(),
            question: q.question.clone(),
            image_url: q.image_url.clone(),
            choices: q.choices.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct LibraryTemplateDetail {
    #[serde(flatten)]
    pub template: LibraryTemplate,
    pub questions: Vec<PublicQuestion>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TemplateRef {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LibraryDocument {
    pub id: Uuid,
    pub title: String,
    pub pricing: String,
    pub author_name: String,
    /// Subject of the attached template's bank, if the document is attached to one.
    pub subject_name: Option<String>,
    pub school: Option<String>,
    pub template: Option<TemplateRef>,
    pub block_count: usize,
    pub preview_blocks: usize,
    pub entitled: bool,
    pub published_at: Option<DateTime<Utc>>,
}

// ---------- orders ----------

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Order {
    pub id: Uuid,
    pub item_type: String,
    pub item_id: Uuid,
    pub amount_vnd: i32,
    pub currency: String,
    pub status: String,
    pub qr_payload: String,
    pub created_at: DateTime<Utc>,
    pub paid_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct TemplateUnlock {
    pub user_id: Uuid,
    pub item_type: String,
    pub item_id: Uuid,
    pub order_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}
