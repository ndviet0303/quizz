use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, patch},
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    AppState,
    auth::extractor::AuthUser,
    error::{AppError, AppResult},
    extract::{ApiJson, ApiPath},
    models::SubjectSummary,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/subjects", get(list).post(create))
        .route("/api/subjects/{id}", patch(rename).delete(remove))
}

#[derive(Deserialize)]
struct NameBody {
    name: String,
}

/// Lowercase, runs of non-alphanumerics (Unicode letters kept) collapse to `-`, edges trimmed.
pub fn slugify(name: &str) -> String {
    let mut slug = String::new();
    let mut pending_dash = false;
    for c in name.trim().chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            if pending_dash && !slug.is_empty() {
                slug.push('-');
            }
            pending_dash = false;
            slug.push(c);
        } else {
            pending_dash = true;
        }
    }
    slug
}

fn parse_name(body: &NameBody) -> AppResult<(String, String)> {
    let name = body.name.trim().to_string();
    let len = name.chars().count();
    if !(1..=120).contains(&len) {
        return Err(AppError::validation("Tên môn học từ 1 đến 120 ký tự."));
    }
    let slug = slugify(&name);
    if slug.is_empty() {
        return Err(AppError::validation("Tên môn học không hợp lệ."));
    }
    Ok((name, slug))
}

const SELECT_ONE: &str = "select s.id, s.name, s.slug, count(b.id) as bank_count, s.created_at \
     from subjects s left join question_banks b on b.subject_id = s.id \
     where s.user_id = $1";

async fn list(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> AppResult<Json<Vec<SubjectSummary>>> {
    let rows = sqlx::query_as::<_, SubjectSummary>(&format!(
        "{SELECT_ONE} group by s.id order by s.created_at, s.id"
    ))
    .bind(user.id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows))
}

fn map_unique(e: sqlx::Error) -> AppError {
    match e {
        sqlx::Error::Database(d) if d.is_unique_violation() => {
            AppError::conflict("Môn học này đã tồn tại.")
        }
        other => other.into(),
    }
}

async fn create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiJson(body): ApiJson<NameBody>,
) -> AppResult<(StatusCode, Json<SubjectSummary>)> {
    let (name, slug) = parse_name(&body)?;
    let row = sqlx::query_as::<_, SubjectSummary>(
        "insert into subjects (user_id, name, slug) values ($1, $2, $3) \
         returning id, name, slug, 0::bigint as bank_count, created_at",
    )
    .bind(user.id)
    .bind(name)
    .bind(slug)
    .fetch_one(&state.pool)
    .await
    .map_err(map_unique)?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn rename(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<NameBody>,
) -> AppResult<Json<SubjectSummary>> {
    let (name, slug) = parse_name(&body)?;
    let updated =
        sqlx::query("update subjects set name = $3, slug = $4 where id = $1 and user_id = $2")
            .bind(id)
            .bind(user.id)
            .bind(name)
            .bind(slug)
            .execute(&state.pool)
            .await
            .map_err(map_unique)?;
    if updated.rows_affected() == 0 {
        return Err(AppError::not_found());
    }
    let row =
        sqlx::query_as::<_, SubjectSummary>(&format!("{SELECT_ONE} and s.id = $2 group by s.id"))
            .bind(user.id)
            .bind(id)
            .fetch_one(&state.pool)
            .await?;
    Ok(Json(row))
}

async fn remove(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<StatusCode> {
    let mut tx = state.pool.begin().await?;
    let unlocked: bool = sqlx::query_scalar(
        "select exists(select 1 from template_unlocks tu join exam_templates t on t.id = tu.item_id \
         join question_banks b on b.id = t.bank_id \
         where tu.item_type = 'template' and b.subject_id = $1)",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if unlocked {
        return Err(AppError::conflict(
            "Không thể xóa môn học có mẫu đề đã có người mở khóa.",
        ));
    }
    let r = sqlx::query("delete from subjects where id = $1 and user_id = $2")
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

#[cfg(test)]
mod tests {
    use super::slugify;

    #[test]
    fn slug_keeps_unicode_letters_and_collapses_separators() {
        assert_eq!(slugify("Tiếng Nhật"), "tiếng-nhật");
        assert_eq!(slugify("  IT -- Nihongo 2! "), "it-nihongo-2");
        assert_eq!(slugify("***"), "");
    }
}
