use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use super::{
    clean_school,
    library::{SearchQuery, like_pattern},
};
use crate::{
    AppState,
    auth::extractor::{AuthUser, MaybeUser},
    domain::freemium::{entitled, entitled_in, preview_len, split_markdown_blocks, unlocked_ids},
    error::{AppError, AppResult},
    extract::{ApiJson, ApiPath, ApiQuery, double_option},
    models::{LibraryDocument, StudyDocument, TemplateRef},
};

const MSG_TITLE: &str = "Tiêu đề từ 1 đến 200 ký tự.";
const MSG_PRICING: &str = "Gói không hợp lệ.";
const MSG_HAS_UNLOCKS: &str = "Không thể xóa tài liệu đã có người mở khóa.";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/documents", get(list).post(create))
        .route(
            "/api/documents/{id}",
            get(detail).patch(update).delete(remove),
        )
        .route("/api/library/documents", get(library_list))
        .route("/api/library/documents/{id}", get(library_detail))
}

fn clean_title(title: &str) -> AppResult<String> {
    let t = title.trim();
    if (1..=200).contains(&t.chars().count()) {
        Ok(t.to_string())
    } else {
        Err(AppError::validation(MSG_TITLE))
    }
}

/// A template the caller owns or one that is public; anything else is "not found".
async fn require_template(pool: &PgPool, user_id: Uuid, template_id: Uuid) -> AppResult<()> {
    let ok: bool = sqlx::query_scalar(
        "select exists(select 1 from exam_templates where id = $1 and (user_id = $2 or is_public))",
    )
    .bind(template_id)
    .bind(user_id)
    .fetch_one(pool)
    .await?;
    if ok {
        Ok(())
    } else {
        Err(AppError::not_found())
    }
}

// ---------- own documents ----------

#[derive(Serialize, FromRow)]
struct DocumentItem {
    id: Uuid,
    title: String,
    is_public: bool,
    pricing: String,
    template_id: Option<Uuid>,
    updated_at: DateTime<Utc>,
}

async fn list(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> AppResult<Json<Vec<DocumentItem>>> {
    Ok(Json(
        sqlx::query_as::<_, DocumentItem>(
            "select id, title, is_public, pricing, template_id, updated_at from study_documents \
             where user_id = $1 order by created_at desc, id",
        )
        .bind(user.id)
        .fetch_all(&state.pool)
        .await?,
    ))
}

#[derive(Serialize)]
struct DocumentOut {
    #[serde(flatten)]
    doc: StudyDocument,
    template: Option<TemplateRef>,
}

async fn document_out(pool: &PgPool, user_id: Uuid, id: Uuid) -> AppResult<DocumentOut> {
    let doc = sqlx::query_as::<_, StudyDocument>(
        "select * from study_documents where id = $1 and user_id = $2",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(AppError::not_found)?;
    let template = match doc.template_id {
        Some(tid) => {
            sqlx::query_as::<_, (Uuid, String)>("select id, name from exam_templates where id = $1")
                .bind(tid)
                .fetch_optional(pool)
                .await?
                .map(|(id, name)| TemplateRef { id, name })
        }
        None => None,
    };
    Ok(DocumentOut { doc, template })
}

#[derive(Deserialize)]
struct CreateBody {
    title: String,
    #[serde(default)]
    content_md: String,
    template_id: Option<Uuid>,
}

async fn create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiJson(body): ApiJson<CreateBody>,
) -> AppResult<(StatusCode, Json<DocumentOut>)> {
    let title = clean_title(&body.title)?;
    if let Some(tid) = body.template_id {
        require_template(&state.pool, user.id, tid).await?;
    }
    let id: Uuid = sqlx::query_scalar(
        "insert into study_documents (user_id, title, content_md, template_id) \
         values ($1, $2, $3, $4) returning id",
    )
    .bind(user.id)
    .bind(title)
    .bind(body.content_md)
    .bind(body.template_id)
    .fetch_one(&state.pool)
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(document_out(&state.pool, user.id, id).await?),
    ))
}

async fn detail(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<Json<DocumentOut>> {
    Ok(Json(document_out(&state.pool, user.id, id).await?))
}

#[derive(Deserialize)]
struct PatchBody {
    title: Option<String>,
    content_md: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    template_id: Option<Option<Uuid>>,
    is_public: Option<bool>,
    pricing: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    school: Option<Option<String>>,
}

async fn update(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<PatchBody>,
) -> AppResult<Json<DocumentOut>> {
    document_out(&state.pool, user.id, id).await?;
    let title = body.title.as_deref().map(clean_title).transpose()?;
    if body
        .pricing
        .as_deref()
        .is_some_and(|p| p != "free" && p != "freemium")
    {
        return Err(AppError::validation(MSG_PRICING));
    }
    if let Some(Some(tid)) = body.template_id {
        require_template(&state.pool, user.id, tid).await?;
    }
    let school = body.school.map(clean_school).transpose()?;
    sqlx::query(
        "update study_documents set title = coalesce($2, title), \
         content_md = coalesce($3, content_md), \
         template_id = case when $4 then $5 else template_id end, \
         is_public = coalesce($6, is_public), pricing = coalesce($7, pricing), \
         published_at = case when $6 is true and published_at is null then now() else published_at end, \
         school = case when $8 then $9 else school end \
         where id = $1",
    )
    .bind(id)
    .bind(title)
    .bind(body.content_md)
    .bind(body.template_id.is_some())
    .bind(body.template_id.flatten())
    .bind(body.is_public)
    .bind(body.pricing)
    .bind(school.is_some())
    .bind(school.flatten())
    .execute(&state.pool)
    .await?;
    Ok(Json(document_out(&state.pool, user.id, id).await?))
}

async fn remove(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<StatusCode> {
    document_out(&state.pool, user.id, id).await?;
    let unlocked: bool = sqlx::query_scalar(
        "select exists(select 1 from template_unlocks where item_type = 'document' and item_id = $1)",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    if unlocked {
        return Err(AppError::conflict(MSG_HAS_UNLOCKS));
    }
    sqlx::query("delete from study_documents where id = $1 and user_id = $2")
        .bind(id)
        .bind(user.id)
        .execute(&state.pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------- library ----------

#[derive(FromRow)]
struct LibRow {
    id: Uuid,
    title: String,
    content_md: String,
    pricing: String,
    user_id: Uuid,
    author_name: String,
    template_id: Option<Uuid>,
    template_name: Option<String>,
    subject_name: Option<String>,
    school: Option<String>,
    published_at: Option<DateTime<Utc>>,
}

const LIB_SELECT: &str = "select d.id, d.title, d.content_md, d.pricing, d.user_id, \
    u.display_name as author_name, d.template_id, t.name as template_name, \
    s.name as subject_name, d.school, d.published_at \
    from study_documents d join users u on u.id = d.user_id \
    left join exam_templates t on t.id = d.template_id \
    left join question_banks b on b.id = t.bank_id left join subjects s on s.id = b.subject_id";

#[derive(Serialize)]
struct LibraryDocumentDetail {
    #[serde(flatten)]
    doc: LibraryDocument,
    content_md: String,
}

async fn present(
    state: &AppState,
    viewer: Option<Uuid>,
    row: LibRow,
) -> AppResult<(LibraryDocument, Vec<String>)> {
    let blocks = split_markdown_blocks(&row.content_md);
    let can_see_all = entitled(
        &state.pool,
        viewer,
        row.user_id,
        &row.pricing,
        "document",
        row.id,
    )
    .await?;
    let preview_blocks = preview_len(blocks.len());
    let block_count = blocks.len();
    let visible = if can_see_all {
        blocks
    } else {
        blocks.into_iter().take(preview_blocks).collect()
    };
    let template = row
        .template_id
        .zip(row.template_name)
        .map(|(id, name)| TemplateRef { id, name });
    Ok((
        LibraryDocument {
            id: row.id,
            title: row.title,
            pricing: row.pricing,
            author_name: row.author_name,
            subject_name: row.subject_name,
            school: row.school,
            template,
            block_count,
            preview_blocks,
            entitled: can_see_all,
            published_at: row.published_at,
        },
        visible,
    ))
}

#[derive(FromRow)]
struct LibListRow {
    id: Uuid,
    title: String,
    pricing: String,
    user_id: Uuid,
    author_name: String,
    template_id: Option<Uuid>,
    template_name: Option<String>,
    subject_name: Option<String>,
    school: Option<String>,
    published_at: Option<DateTime<Utc>>,
    block_count: i64,
}

async fn library_list(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    ApiQuery(q): ApiQuery<SearchQuery>,
) -> AppResult<Json<Vec<LibraryDocument>>> {
    // block_count mirrors `split_markdown_blocks` so content_md never leaves the database here
    let rows = sqlx::query_as::<_, LibListRow>(
        r"select d.id, d.title, d.pricing, d.user_id, u.display_name as author_name, d.template_id,
         t.name as template_name, s.name as subject_name, d.school, d.published_at,
         case when btrim(d.content_md, E' \t\r\n') = '' then 0::bigint else
         cardinality(regexp_split_to_array(btrim(d.content_md, E' \t\r\n'), E'\n[ \t]*\n'))::bigint end
         as block_count
         from study_documents d join users u on u.id = d.user_id
         left join exam_templates t on t.id = d.template_id
         left join question_banks b on b.id = t.bank_id left join subjects s on s.id = b.subject_id
         where d.is_public and ($1::text is null or d.title ilike $1 or t.name ilike $1
           or s.name ilike $1 or d.school ilike $1)
         order by d.published_at desc nulls last, d.id limit 200",
    )
    .bind(like_pattern(q.q.as_deref()))
    .fetch_all(&state.pool)
    .await?;
    let viewer = user.map(|u| u.id);
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let unlocked = unlocked_ids(&state.pool, viewer, "document", &ids).await?;
    let out = rows
        .into_iter()
        .map(|row| {
            let block_count = row.block_count as usize;
            LibraryDocument {
                preview_blocks: preview_len(block_count),
                entitled: entitled_in(&unlocked, viewer, row.user_id, &row.pricing, row.id),
                block_count,
                template: row
                    .template_id
                    .zip(row.template_name)
                    .map(|(id, name)| TemplateRef { id, name }),
                id: row.id,
                title: row.title,
                pricing: row.pricing,
                author_name: row.author_name,
                subject_name: row.subject_name,
                school: row.school,
                published_at: row.published_at,
            }
        })
        .collect();
    Ok(Json(out))
}

async fn library_detail(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<Json<LibraryDocumentDetail>> {
    let viewer = user.map(|u| u.id);
    let row = sqlx::query_as::<_, LibRow>(&format!(
        "{LIB_SELECT} where d.id = $1 and (d.is_public or d.user_id = $2)"
    ))
    .bind(id)
    .bind(viewer)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(AppError::not_found)?;
    let (doc, visible) = present(&state, viewer, row).await?;
    Ok(Json(LibraryDocumentDetail {
        doc,
        content_md: visible.join("\n\n"),
    }))
}
