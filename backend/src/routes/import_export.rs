use std::collections::HashMap;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderName, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use axum_extra::extract::Multipart;
use serde::Deserialize;
use sqlx::{Postgres, QueryBuilder, Transaction};
use uuid::Uuid;

use super::{
    bank_detail,
    decks::{deck_cards, deck_detail, deck_summary, insert_deck_with_cards},
    owned_bank,
    subjects::slugify,
};
use crate::{
    AppState,
    auth::extractor::AuthUser,
    domain::{
        bank_io::{self, ParsedBank},
        deck_io::{self, DeckExport},
    },
    error::{AppError, AppResult},
    extract::{ApiPath, ApiQuery},
    models::{BankDetail, DeckDetail},
};

const MAX_FILE_BYTES: usize = 5 * 1024 * 1024;
const MSG_FILE: &str = "Chỉ hỗ trợ file .json hoặc .xlsx tối đa 5 MB.";
const XLSX_MIME: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

pub fn router() -> Router<AppState> {
    // multipart framing adds a little on top of the 5 MB file itself
    let limit = DefaultBodyLimit::max(MAX_FILE_BYTES + 64 * 1024);
    Router::new()
        .route("/api/banks/import", post(import_bank).layer(limit))
        .route("/api/banks/{id}/export", get(export_bank))
        .route("/api/decks/import", post(import_deck).layer(limit))
        .route("/api/decks/{id}/export", get(export_deck))
}

// ---------- upload parsing ----------

struct Upload {
    filename: String,
    bytes: Vec<u8>,
    fields: HashMap<String, String>,
}

impl Upload {
    fn field(&self, key: &str) -> Option<&str> {
        self.fields
            .get(key)
            .map(|v| v.trim())
            .filter(|v| !v.is_empty())
    }

    fn is_xlsx(&self) -> bool {
        self.filename.to_lowercase().ends_with(".xlsx")
    }

    fn text(&self) -> Result<&str, String> {
        std::str::from_utf8(&self.bytes).map_err(|_| "Invalid JSON format".to_string())
    }
}

async fn read_upload(mut multipart: Multipart) -> AppResult<Upload> {
    let bad_file = |_| AppError::validation(MSG_FILE);
    let mut upload = Upload {
        filename: String::new(),
        bytes: Vec::new(),
        fields: HashMap::new(),
    };
    let mut has_file = false;
    while let Some(field) = multipart.next_field().await.map_err(bad_file)? {
        let name = field.name().unwrap_or_default().to_string();
        if name == "file" {
            upload.filename = field.file_name().unwrap_or_default().to_string();
            upload.bytes = field.bytes().await.map_err(bad_file)?.to_vec();
            has_file = true;
        } else {
            let value = field.text().await.map_err(bad_file)?;
            upload.fields.insert(name, value);
        }
    }
    let lower = upload.filename.to_lowercase();
    let supported = lower.ends_with(".json") || lower.ends_with(".xlsx");
    if !has_file || !supported || upload.bytes.len() > MAX_FILE_BYTES {
        return Err(AppError::validation(MSG_FILE));
    }
    Ok(upload)
}

fn parse_uuid(value: &str) -> AppResult<Uuid> {
    value.parse().map_err(|_| AppError::not_found())
}

// ---------- download helpers ----------

fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn attachment(name: &str, fallback: &str, ext: &str, mime: &str, body: Vec<u8>) -> Response {
    let slug = slugify(name);
    let ascii: String = slug
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    let ascii = if ascii.is_empty() {
        fallback.to_string()
    } else {
        ascii
    };
    let mut disposition = format!("attachment; filename=\"{ascii}.{ext}\"");
    if slug != ascii && !slug.is_empty() {
        disposition.push_str(&format!(
            "; filename*=UTF-8''{}.{ext}",
            percent_encode(&slug)
        ));
    }
    let headers: [(HeaderName, HeaderValue); 2] = [
        (
            header::CONTENT_TYPE,
            HeaderValue::from_str(mime).expect("static mime"),
        ),
        (
            header::CONTENT_DISPOSITION,
            HeaderValue::from_str(&disposition).expect("ASCII disposition"),
        ),
    ];
    (StatusCode::OK, headers, body).into_response()
}

#[derive(Deserialize)]
struct FormatQuery {
    format: Option<String>,
}

fn export_format(q: &FormatQuery) -> AppResult<&'static str> {
    match q.format.as_deref().unwrap_or("json") {
        "json" => Ok("json"),
        "xlsx" => Ok("xlsx"),
        _ => Err(AppError::validation(
            "Định dạng xuất phải là json hoặc xlsx.",
        )),
    }
}

// ---------- banks ----------

pub async fn insert_subject(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    name: &str,
) -> AppResult<Uuid> {
    Ok(sqlx::query_scalar(
        "insert into subjects (user_id, name, slug) values ($1, $2, $3) returning id",
    )
    .bind(user_id)
    .bind(name)
    .bind(slugify(name))
    .fetch_one(&mut **tx)
    .await?)
}

/// Rows per multi-row INSERT (500 x 12 binds stays far below Postgres' 65535-bind limit).
const INSERT_CHUNK: usize = 500;

/// Inserts the bank, its templates and its questions; `title` overrides the parsed bank name.
pub async fn insert_bank_with_content(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    subject_id: Uuid,
    parsed: &ParsedBank,
    title: Option<&str>,
) -> AppResult<Uuid> {
    let meta = &parsed.metadata;
    let title = title
        .map(str::to_string)
        .or_else(|| meta.bank_name.clone())
        .unwrap_or_else(|| meta.subject.clone());
    let bank_id: Uuid = sqlx::query_scalar(
        "insert into question_banks (user_id, subject_id, title, version, author) \
         values ($1, $2, $3, $4, $5) returning id",
    )
    .bind(user_id)
    .bind(subject_id)
    .bind(title)
    .bind(&meta.version)
    .bind(&meta.author)
    .fetch_one(&mut **tx)
    .await?;

    for (chunk_no, chunk) in parsed.questions.chunks(INSERT_CHUNK).enumerate() {
        let mut qb = QueryBuilder::<Postgres>::new(
            "insert into questions (bank_id, user_id, type, question_type, difficulty, chapter, question, \
             image_url, choices, answer, explanation, position) ",
        );
        qb.push_values(chunk.iter().enumerate(), |mut row, (i, q)| {
            row.push_bind(bank_id)
                .push_bind(user_id)
                .push_bind(&q.r#type)
                .push_bind(&q.question_type)
                .push_bind(&q.difficulty)
                .push_bind(&q.chapter)
                .push_bind(&q.question)
                .push_bind(&q.image_url)
                .push_bind(q.choices.as_ref().map(sqlx::types::Json))
                .push_bind(&q.answer)
                .push_bind(&q.explanation)
                .push_bind((chunk_no * INSERT_CHUNK + i + 1) as i32);
        });
        qb.build().execute(&mut **tx).await?;
    }
    for chunk in parsed.templates.chunks(INSERT_CHUNK) {
        let mut qb = QueryBuilder::<Postgres>::new(
            "insert into exam_templates (bank_id, user_id, name, description, mode, time_limit_seconds, \
             shuffle_questions, shuffle_answers, rules) ",
        );
        qb.push_values(chunk, |mut row, t| {
            row.push_bind(bank_id)
                .push_bind(user_id)
                .push_bind(&t.name)
                .push_bind(&t.description)
                .push_bind(&t.mode)
                .push_bind(t.time_limit_seconds)
                .push_bind(t.shuffle_questions)
                .push_bind(t.shuffle_answers)
                .push_bind(sqlx::types::Json(&t.rules));
        });
        qb.build().execute(&mut **tx).await?;
    }
    Ok(bank_id)
}

async fn import_bank(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    multipart: Multipart,
) -> AppResult<(StatusCode, Json<BankDetail>)> {
    let upload = read_upload(multipart).await?;
    let subject_id = parse_uuid(upload.field("subject_id").ok_or_else(AppError::not_found)?)?;
    let subject_name: String =
        sqlx::query_scalar("select name from subjects where id = $1 and user_id = $2")
            .bind(subject_id)
            .bind(user.id)
            .fetch_optional(&state.pool)
            .await?
            .ok_or_else(AppError::not_found)?;
    let bank_name = upload.field("bank_name");
    check_len(bank_name)?;

    let parsed = if upload.is_xlsx() {
        let (bytes, subject, name) = (
            upload.bytes.clone(),
            subject_name.clone(),
            bank_name.map(str::to_owned),
        );
        tokio::task::spawn_blocking(move || {
            bank_io::parse_bank_xlsx(&bytes, &subject, name.as_deref())
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
    } else {
        upload.text().and_then(bank_io::parse_bank_json)
    }
    .map_err(AppError::Validation)?;

    let mut tx = state.pool.begin().await?;
    let bank_id =
        insert_bank_with_content(&mut tx, user.id, subject_id, &parsed, bank_name).await?;
    tx.commit().await?;

    let bank = owned_bank(&state.pool, user.id, bank_id).await?;
    Ok((
        StatusCode::CREATED,
        Json(bank_detail(&state.pool, bank).await?),
    ))
}

async fn export_bank(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
    ApiQuery(q): ApiQuery<FormatQuery>,
) -> AppResult<Response> {
    let format = export_format(&q)?;
    let bank = owned_bank(&state.pool, user.id, id).await?;
    let detail = bank_detail(&state.pool, bank).await?;
    Ok(if format == "json" {
        attachment(
            &detail.title,
            "bank",
            "json",
            "application/json",
            bank_io::export_bank_json(&detail).into_bytes(),
        )
    } else {
        attachment(
            &detail.title,
            "bank",
            "xlsx",
            XLSX_MIME,
            bank_io::export_bank_xlsx(&detail),
        )
    })
}

// ---------- decks ----------

fn check_len(v: Option<&str>) -> AppResult<()> {
    if v.is_some_and(|v| v.chars().count() > 200) {
        return Err(AppError::validation("Tên tối đa 200 ký tự."));
    }
    Ok(())
}

async fn import_deck(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    multipart: Multipart,
) -> AppResult<(StatusCode, Json<DeckDetail>)> {
    let upload = read_upload(multipart).await?;
    let title = upload.field("title");
    check_len(title)?;
    let subject_id = match upload.field("subject_id") {
        Some(raw) => {
            let id = parse_uuid(raw)?;
            let owned: bool = sqlx::query_scalar(
                "select exists(select 1 from subjects where id = $1 and user_id = $2)",
            )
            .bind(id)
            .bind(user.id)
            .fetch_one(&state.pool)
            .await?;
            if !owned {
                return Err(AppError::not_found());
            }
            Some(id)
        }
        None => None,
    };

    let parsed = if upload.is_xlsx() {
        let (bytes, t) = (upload.bytes.clone(), title.unwrap_or_default().to_owned());
        tokio::task::spawn_blocking(move || deck_io::parse_deck_xlsx(&bytes, &t))
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?
    } else {
        upload.text().and_then(deck_io::parse_deck_json)
    }
    .map_err(AppError::Validation)?;

    let mut tx = state.pool.begin().await?;
    let deck_id =
        insert_deck_with_cards(&mut tx, user.id, subject_id, &parsed, title, "private").await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(deck_detail(&state.pool, user.id, deck_id).await?),
    ))
}

async fn export_deck(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
    ApiQuery(q): ApiQuery<FormatQuery>,
) -> AppResult<Response> {
    let format = export_format(&q)?;
    let summary = deck_summary(&state.pool, user.id, id)
        .await?
        .ok_or_else(AppError::not_found)?;
    let (version, subject): (String, Option<String>) = sqlx::query_as(
        "select d.version, s.name from flashcard_decks d left join subjects s on s.id = d.subject_id where d.id = $1",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    let cards = deck_cards(&state.pool, id).await?;
    let export = DeckExport {
        title: &summary.title,
        description: summary.description.as_deref(),
        version: &version,
        subject: subject.as_deref(),
        cards: &cards,
    };
    Ok(if format == "json" {
        attachment(
            &summary.title,
            "deck",
            "json",
            "application/json",
            deck_io::export_deck_json(&export).into_bytes(),
        )
    } else {
        attachment(
            &summary.title,
            "deck",
            "xlsx",
            XLSX_MIME,
            deck_io::export_deck_xlsx(&export),
        )
    })
}
