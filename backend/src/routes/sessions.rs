use std::{collections::HashMap, time::Duration};

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use rand::seq::SliceRandom;
use serde::Deserialize;
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use super::{bank_questions, owned_bank};
use crate::{
    AppState,
    auth::extractor::{AuthUser, MaybeUser},
    domain::{
        freemium::{entitled, preview_len},
        generator::{generate_from_template, shuffle_choices, template_pool},
        interleave::interleave,
        scorer::{is_attempted, is_correct, score_session},
    },
    error::{AppError, AppResult},
    extract::{ApiJson, ApiPath, ApiQuery, ClientIp},
    models::{Question, SessionDetail, SessionSummary, Template},
};

const MSG_COMPLETED: &str = "Phiên thi đã hoàn thành.";

// Guests may start free templates only; the cap keeps anonymous rows from being mass-produced.
const GUEST_LIMIT: usize = 20;
const GUEST_WINDOW: Duration = Duration::from_secs(60);
const GUEST_KEEP_DAYS: i32 = 30;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/sessions", post(create).get(list))
        .route("/api/sessions/mistakes", post(mistakes))
        .route("/api/sessions/mix", post(mix))
        .route(
            "/api/sessions/{id}",
            get(detail).patch(update).delete(remove),
        )
        .route("/api/sessions/{id}/submit", post(submit))
}

/// Summary columns; counts are derived so list queries never load the snapshot.
const SUMMARY_COLS: &str = "id, bank_id, bank_title, template_name, mode, source, status, \
    time_limit_seconds, elapsed_seconds, jsonb_array_length(questions_snapshot)::bigint as question_count, \
    (select count(*) from jsonb_each(user_answers) e where \
        (jsonb_typeof(e.value) = 'string' and btrim(e.value #>> '{}') <> '') or \
        (jsonb_typeof(e.value) = 'array' and exists \
            (select 1 from jsonb_array_elements_text(e.value) x where btrim(x) <> '')))::bigint as attempted_count, \
    score, correct_count, wrong_count, unattempted_count, started_at, ended_at";

#[derive(FromRow)]
struct DetailRow {
    #[sqlx(flatten)]
    summary: SessionSummary,
    #[sqlx(json)]
    questions_snapshot: Vec<Question>,
    #[sqlx(json)]
    user_answers: HashMap<String, Value>,
    #[sqlx(json)]
    flagged_question_ids: Vec<String>,
}

/// `viewer` is the caller, if signed in; a session without an owner (guest practice) is open to anyone holding its id.
pub async fn session_detail(
    pool: &PgPool,
    viewer: Option<Uuid>,
    id: Uuid,
) -> AppResult<SessionDetail> {
    let row = sqlx::query_as::<_, DetailRow>(&format!(
        "select {SUMMARY_COLS}, questions_snapshot, user_answers, flagged_question_ids \
         from exam_sessions where id = $1 and (user_id = $2 or user_id is null)"
    ))
    .bind(id)
    .bind(viewer)
    .fetch_optional(pool)
    .await?
    .ok_or_else(AppError::not_found)?;
    Ok(SessionDetail {
        summary: row.summary,
        questions: row.questions_snapshot,
        user_answers: row.user_answers,
        flagged_question_ids: row.flagged_question_ids,
    })
}

/// What a new session is built from; shared by template, mistake-drill and mix sessions.
pub struct NewSession<'a> {
    /// `None` for a guest session.
    pub user_id: Option<Uuid>,
    pub bank_id: Uuid,
    pub bank_title: &'a str,
    pub template_id: Option<Uuid>,
    pub template_name: &'a str,
    pub mode: &'a str,
    pub time_limit_seconds: Option<i32>,
    pub source: &'a str,
    pub questions: &'a [Question],
}

pub async fn insert_session(pool: &PgPool, s: NewSession<'_>) -> AppResult<Uuid> {
    Ok(sqlx::query_scalar(
        "insert into exam_sessions (bank_id, template_id, user_id, mode, time_limit_seconds, \
         questions_snapshot, source, template_name, bank_title) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9) returning id",
    )
    .bind(s.bank_id)
    .bind(s.template_id)
    .bind(s.user_id)
    .bind(s.mode)
    .bind(s.time_limit_seconds)
    .bind(sqlx::types::Json(s.questions))
    .bind(s.source)
    .bind(s.template_name)
    .bind(s.bank_title)
    .fetch_one(pool)
    .await?)
}

#[derive(FromRow)]
struct Content {
    #[sqlx(json)]
    questions_snapshot: Vec<Question>,
    #[sqlx(json)]
    user_answers: HashMap<String, Value>,
    #[sqlx(json)]
    flagged_question_ids: Vec<String>,
}

#[derive(Deserialize)]
struct CreateBody {
    template_id: Uuid,
}

async fn create(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    ClientIp(ip): ClientIp,
    ApiJson(body): ApiJson<CreateBody>,
) -> AppResult<(StatusCode, Json<SessionDetail>)> {
    let pool = &state.pool;
    let viewer = user.map(|u| u.id);
    if viewer.is_none() {
        let r = state
            .limiter
            .check(&format!("guest-session:{ip}"), GUEST_LIMIT, GUEST_WINDOW);
        if !r.allowed {
            return Err(AppError::RateLimited {
                retry_after_secs: r.retry_after_secs,
            });
        }
    }
    let template = sqlx::query_as::<_, Template>(
        "select * from exam_templates where id = $1 and (user_id = $2 or is_public)",
    )
    .bind(body.template_id)
    .bind(viewer)
    .fetch_optional(pool)
    .await?
    .ok_or_else(AppError::not_found)?;
    if viewer.is_none() {
        // freemium needs an account (unlocking is per user)
        if template.pricing != "free" {
            return Err(AppError::unauthorized());
        }
        sqlx::query(
            "delete from exam_sessions where user_id is null \
             and started_at < now() - make_interval(days => $1)",
        )
        .bind(GUEST_KEEP_DAYS)
        .execute(pool)
        .await?;
    }

    let mut questions = bank_questions(pool, template.bank_id).await?;
    let full_access = entitled(
        pool,
        viewer,
        template.user_id,
        &template.pricing,
        "template",
        template.id,
    )
    .await?;
    if !full_access {
        let pool_ids: Vec<Uuid> = template_pool(&questions, &template.rules)
            .iter()
            .map(|q| q.id)
            .collect();
        let allowed = &pool_ids[..preview_len(pool_ids.len())];
        questions.retain(|q| allowed.contains(&q.id));
    }
    let chosen = generate_from_template(&questions, &template, &mut rand::rng())?;
    let bank_title: String = sqlx::query_scalar("select title from question_banks where id = $1")
        .bind(template.bank_id)
        .fetch_one(pool)
        .await?;
    let id = insert_session(
        pool,
        NewSession {
            user_id: viewer,
            bank_id: template.bank_id,
            bank_title: &bank_title,
            template_id: Some(template.id),
            template_name: &template.name,
            mode: &template.mode,
            time_limit_seconds: template.time_limit_seconds,
            source: "template",
            questions: &chosen,
        },
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(session_detail(pool, viewer, id).await?),
    ))
}

#[derive(Deserialize)]
struct BankBody {
    bank_id: Uuid,
    count: Option<i64>,
}

const MSG_NO_MISTAKES: &str = "Bạn chưa có câu hỏi nào trả lời sai trong ngân hàng này.";
const MSG_MIX_COUNT: &str = "Số câu phải từ 1 đến 200.";

/// Practice session from a list of questions of one of the caller's banks.
async fn start_practice(
    state: &AppState,
    user_id: Uuid,
    bank: &crate::models::QuestionBank,
    source: &str,
    name: &str,
    questions: &[Question],
) -> AppResult<(StatusCode, Json<SessionDetail>)> {
    let id = insert_session(
        &state.pool,
        NewSession {
            user_id: Some(user_id),
            bank_id: bank.id,
            bank_title: &bank.title,
            template_id: None,
            template_name: name,
            mode: "practice",
            time_limit_seconds: None,
            source,
            questions,
        },
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(session_detail(&state.pool, Some(user_id), id).await?),
    ))
}

async fn mistakes(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiJson(body): ApiJson<BankBody>,
) -> AppResult<(StatusCode, Json<SessionDetail>)> {
    let bank = owned_bank(&state.pool, user.id, body.bank_id).await?;
    // the join drops stats of questions that were deleted from the bank
    let mut questions = sqlx::query_as::<_, Question>(
        "select q.* from question_stats s join questions q on q.id = s.question_id \
         where s.user_id = $1 and s.bank_id = $2 and s.wrong_count > 0 \
         order by s.wrong_count desc, s.attempts desc, q.position, q.id",
    )
    .bind(user.id)
    .bind(bank.id)
    .fetch_all(&state.pool)
    .await?;
    if questions.is_empty() {
        return Err(AppError::validation(MSG_NO_MISTAKES));
    }
    {
        // ThreadRng is not Send, so it must be gone before the next await
        let mut rng = rand::rng();
        questions.shuffle(&mut rng);
        shuffle_choices(&mut questions, &mut rng);
    }
    let name = format!("Ôn tập {} câu hay sai", questions.len());
    start_practice(&state, user.id, &bank, "mistake", &name, &questions).await
}

async fn mix(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiJson(body): ApiJson<BankBody>,
) -> AppResult<(StatusCode, Json<SessionDetail>)> {
    let count = body.count.unwrap_or(20);
    if !(1..=200).contains(&count) {
        return Err(AppError::validation(MSG_MIX_COUNT));
    }
    let bank = owned_bank(&state.pool, user.id, body.bank_id).await?;
    let all = bank_questions(&state.pool, bank.id).await?;
    let (questions, chapters) = {
        // ThreadRng is not Send, so it must be gone before the next await
        let mut rng = rand::rng();
        let (mut picked, chapters) = interleave(all, count as usize, &mut rng)?;
        shuffle_choices(&mut picked, &mut rng);
        (picked, chapters)
    };
    let name = format!("Trộn xen kẽ {} câu · {chapters} chương", questions.len());
    start_practice(&state, user.id, &bank, "mix", &name, &questions).await
}

#[derive(Deserialize)]
struct ListQuery {
    bank_id: Option<Uuid>,
    status: Option<String>,
}

async fn list(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiQuery(q): ApiQuery<ListQuery>,
) -> AppResult<Json<Vec<SessionSummary>>> {
    if q.status
        .as_deref()
        .is_some_and(|s| s != "in_progress" && s != "completed")
    {
        return Err(AppError::validation("Trạng thái phiên thi không hợp lệ."));
    }
    let rows = sqlx::query_as::<_, SessionSummary>(&format!(
        "select {SUMMARY_COLS} from exam_sessions where user_id = $1 \
         and ($2::uuid is null or bank_id = $2) and ($3::text is null or status = $3) \
         order by started_at desc, id"
    ))
    .bind(user.id)
    .bind(q.bank_id)
    .bind(q.status)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows))
}

async fn detail(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<Json<SessionDetail>> {
    Ok(Json(
        session_detail(&state.pool, user.map(|u| u.id), id).await?,
    ))
}

#[derive(Deserialize)]
struct PatchBody {
    user_answers: Option<HashMap<String, Value>>,
    elapsed_seconds: Option<i32>,
    flagged_question_ids: Option<Vec<String>>,
}

fn valid_answer(v: &Value) -> bool {
    match v {
        Value::Null | Value::String(_) => true,
        Value::Array(items) => items.iter().all(Value::is_string),
        _ => false,
    }
}

async fn update(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<PatchBody>,
) -> AppResult<Json<SessionSummary>> {
    let viewer = user.map(|u| u.id);
    let (status, ids): (String, Vec<Uuid>) = sqlx::query_as(
        "select status, coalesce((select array_agg((e->>'id')::uuid) \
         from jsonb_array_elements(questions_snapshot) e), '{}') \
         from exam_sessions where id = $1 and (user_id = $2 or user_id is null)",
    )
    .bind(id)
    .bind(viewer)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(AppError::not_found)?;
    if status == "completed" {
        return Err(AppError::conflict(MSG_COMPLETED));
    }
    if body.elapsed_seconds.is_some_and(|e| e < 0) {
        return Err(AppError::validation("Thời gian làm bài không hợp lệ."));
    }
    let in_snapshot = |k: &String| k.parse::<Uuid>().is_ok_and(|u| ids.contains(&u));
    if let Some(answers) = &body.user_answers
        && !(answers.keys().all(in_snapshot) && answers.values().all(valid_answer))
    {
        return Err(AppError::validation("Câu trả lời không hợp lệ."));
    }
    if let Some(flagged) = &body.flagged_question_ids
        && !flagged.iter().all(in_snapshot)
    {
        return Err(AppError::validation(
            "Danh sách câu đã gắn cờ không hợp lệ.",
        ));
    }

    let done = sqlx::query(
        "update exam_sessions set user_answers = coalesce($3, user_answers), \
         elapsed_seconds = coalesce($4, elapsed_seconds), \
         flagged_question_ids = coalesce($5, flagged_question_ids) \
         where id = $1 and (user_id = $2 or user_id is null) and status = 'in_progress'",
    )
    .bind(id)
    .bind(viewer)
    .bind(body.user_answers.map(sqlx::types::Json))
    .bind(body.elapsed_seconds)
    .bind(body.flagged_question_ids.map(sqlx::types::Json))
    .execute(&state.pool)
    .await?;
    if done.rows_affected() == 0 {
        return Err(AppError::conflict(MSG_COMPLETED));
    }
    Ok(Json(session_detail(&state.pool, viewer, id).await?.summary))
}

async fn remove(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<StatusCode> {
    let done = sqlx::query("delete from exam_sessions where id = $1 and user_id = $2")
        .bind(id)
        .bind(user.id)
        .execute(&state.pool)
        .await?;
    if done.rows_affected() == 0 {
        return Err(AppError::not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn submit(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<Json<SessionDetail>> {
    let viewer = user.map(|u| u.id);
    let mut tx = state.pool.begin().await?;
    // the row lock makes a concurrent double submit wait and then see "completed"
    let (status, time_limit, elapsed, owner) =
        sqlx::query_as::<_, (String, Option<i32>, i32, Option<Uuid>)>(
            "select status, time_limit_seconds, elapsed_seconds, user_id from exam_sessions \
             where id = $1 and (user_id = $2 or user_id is null) for update",
        )
        .bind(id)
        .bind(viewer)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(AppError::not_found)?;

    if status != "completed" {
        let content = sqlx::query_as::<_, Content>(
            "select questions_snapshot, user_answers, flagged_question_ids from exam_sessions where id = $1",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        let (questions, flagged) = (content.questions_snapshot, content.flagged_question_ids);
        let by_id: HashMap<Uuid, Value> = content
            .user_answers
            .into_iter()
            .filter_map(|(k, v)| Some((k.parse().ok()?, v)))
            .collect();
        let summary = score_session(&questions, &by_id);
        let elapsed = time_limit.map_or(elapsed, |limit| elapsed.min(limit));

        sqlx::query(
            "update exam_sessions set status = 'completed', ended_at = now(), elapsed_seconds = $2, \
             score = $3, correct_count = $4, wrong_count = $5, unattempted_count = $6 where id = $1",
        )
        .bind(id)
        .bind(elapsed)
        .bind(f64::from(summary.percent))
        .bind(summary.correct as i32)
        .bind(summary.wrong as i32)
        .bind(summary.unattempted as i32)
        .execute(&mut *tx)
        .await?;

        // guest sessions have no owner to attach per-question stats to
        if let Some(owner) = owner {
            let (mut qids, mut attempts, mut wrongs, mut flags) = (vec![], vec![], vec![], vec![]);
            for q in &questions {
                let answer = by_id.get(&q.id);
                let attempted = answer.is_some_and(is_attempted);
                qids.push(q.id);
                attempts.push(i32::from(attempted));
                wrongs.push(i32::from(
                    answer.is_some_and(|a| attempted && !is_correct(q, a)),
                ));
                flags.push(flagged.contains(&q.id.to_string()));
            }
            // questions deleted since the session started are skipped by the join
            sqlx::query(
            "insert into question_stats (user_id, bank_id, question_id, attempts, wrong_count, is_flagged, last_attempted_at) \
             select $1, q.bank_id, t.id, t.attempts, t.wrong, t.flagged, case when t.attempts > 0 then now() end \
             from unnest($2::uuid[], $3::int[], $4::int[], $5::bool[]) as t(id, attempts, wrong, flagged) \
             join questions q on q.id = t.id where t.attempts > 0 or t.flagged \
             on conflict (user_id, question_id) do update set \
               attempts = question_stats.attempts + excluded.attempts, \
               wrong_count = question_stats.wrong_count + excluded.wrong_count, \
               is_flagged = question_stats.is_flagged or excluded.is_flagged, \
               last_attempted_at = coalesce(excluded.last_attempted_at, question_stats.last_attempted_at)",
        )
        .bind(owner)
        .bind(&qids)
        .bind(&attempts)
        .bind(&wrongs)
        .bind(&flags)
        .execute(&mut *tx)
        .await?;
        }
    }
    tx.commit().await?;
    Ok(Json(session_detail(&state.pool, viewer, id).await?))
}
