use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::post,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    AppState,
    auth::extractor::{AuthUser, MaybeUser},
    domain::freemium::entitled,
    error::{AppError, AppResult},
    extract::{ApiJson, ApiPath},
    models::Order,
};

/// Fixed simulated price; stored on every order so a later change keeps history intact.
pub const UNLOCK_PRICE_VND: i32 = 10_000;

const MSG_ITEM_TYPE: &str = "Loại nội dung không hợp lệ.";
const MSG_AUTHOR: &str = "Bạn là tác giả của nội dung này.";
const MSG_NOT_NEEDED: &str = "Nội dung này không cần mở khóa.";

const ORDER_COLS: &str =
    "id, item_type, item_id, amount_vnd, currency, status, qr_payload, created_at, paid_at";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/orders", post(create))
        .route("/api/orders/{id}/confirm", post(confirm))
}

#[derive(Deserialize)]
struct CreateBody {
    item_type: String,
    item_id: Uuid,
}

async fn create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    ApiJson(body): ApiJson<CreateBody>,
) -> AppResult<(StatusCode, Json<Order>)> {
    let pool = &state.pool;
    let table = match body.item_type.as_str() {
        "template" => "exam_templates",
        "document" => "study_documents",
        _ => return Err(AppError::validation(MSG_ITEM_TYPE)),
    };
    let (author, pricing, is_public): (Uuid, String, bool) = sqlx::query_as(&format!(
        "select user_id, pricing, is_public from {table} where id = $1"
    ))
    .bind(body.item_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(AppError::not_found)?;

    if author == user.id {
        return Err(AppError::validation(MSG_AUTHOR));
    }
    if !is_public || pricing != "freemium" {
        return Err(AppError::validation(MSG_NOT_NEEDED));
    }
    if entitled(
        pool,
        Some(user.id),
        author,
        &pricing,
        &body.item_type,
        body.item_id,
    )
    .await?
    {
        return Err(AppError::AlreadyUnlocked);
    }

    let pending = sqlx::query_as::<_, Order>(&format!(
        "select {ORDER_COLS} from orders where user_id = $1 and item_type = $2 and item_id = $3 \
         and status = 'pending' order by created_at desc limit 1"
    ))
    .bind(user.id)
    .bind(&body.item_type)
    .bind(body.item_id)
    .fetch_optional(pool)
    .await?;
    if let Some(order) = pending {
        return Ok((StatusCode::OK, Json(order)));
    }

    let id = Uuid::new_v4();
    let payload = format!("vietqr-sim|EXAMSTUDIO|{id}|{UNLOCK_PRICE_VND}|VND");
    let order = sqlx::query_as::<_, Order>(&format!(
        "insert into orders (id, user_id, item_type, item_id, amount_vnd, qr_payload) \
         values ($1, $2, $3, $4, $5, $6) returning {ORDER_COLS}"
    ))
    .bind(id)
    .bind(user.id)
    .bind(&body.item_type)
    .bind(body.item_id)
    .bind(UNLOCK_PRICE_VND)
    .bind(payload)
    .fetch_one(pool)
    .await?;
    Ok((StatusCode::CREATED, Json(order)))
}

#[derive(Serialize)]
struct Confirmed {
    order: Order,
    unlocked: bool,
}

/// Byte comparison whose time does not depend on where the inputs first differ.
fn secrets_match(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

async fn confirm(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    headers: HeaderMap,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<Json<Confirmed>> {
    let webhook_ok = match (
        &state.config.payment_webhook_secret,
        headers.get("x-payment-secret"),
    ) {
        (Some(secret), Some(sent)) => secrets_match(secret.as_bytes(), sent.as_bytes()),
        _ => false,
    };
    // a gateway webhook needs no session; otherwise only the buyer may simulate payment
    let owner = if webhook_ok {
        None
    } else {
        let user = user.ok_or_else(AppError::unauthorized)?;
        if !state.config.allow_simulated_payments {
            return Err(AppError::Forbidden(
                "Thanh toán mô phỏng đang bị tắt.".into(),
            ));
        }
        Some(user.id)
    };
    let mut tx = state.pool.begin().await?;
    let existing = sqlx::query_as::<_, Order>(&format!(
        "select {ORDER_COLS} from orders where id = $1 and ($2::uuid is null or user_id = $2) for update"
    ))
    .bind(id)
    .bind(owner)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(AppError::not_found)?;
    // a repeat confirm of a paid order keeps the original paid_at
    let order = match existing.status.as_str() {
        "pending" => {
            sqlx::query_as::<_, Order>(&format!(
                "update orders set status = 'paid', paid_at = now() \
                 where id = $1 and status = 'pending' returning {ORDER_COLS}"
            ))
            .bind(id)
            .fetch_one(&mut *tx)
            .await?
        }
        "paid" => existing,
        _ => {
            return Err(AppError::validation(
                "Đơn hàng không ở trạng thái chờ thanh toán.",
            ));
        }
    };
    sqlx::query(
        "insert into template_unlocks (user_id, item_type, item_id, order_id) \
         select user_id, item_type, item_id, id from orders where id = $1 \
         on conflict do nothing",
    )
    .bind(order.id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Confirmed {
        order,
        unlocked: true,
    }))
}

#[cfg(test)]
mod tests {
    use super::secrets_match;

    #[test]
    fn secrets_match_compares_content_and_length() {
        assert!(secrets_match(b"abc", b"abc"));
        assert!(!secrets_match(b"abc", b"abd"));
        assert!(!secrets_match(b"abc", b"abcd"));
    }
}
