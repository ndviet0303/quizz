use axum::{
    extract::FromRequestParts,
    http::{header::AUTHORIZATION, request::Parts},
};
use axum_extra::extract::CookieJar;

use crate::{AppState, auth::jwt, error::AppError, models::User};

pub const COOKIE_NAME: &str = "exam_studio_token";

/// Bearer header first, cookie otherwise. A present-but-invalid Bearer does not fall back.
fn token_from_parts(parts: &Parts) -> Option<String> {
    let bearer = parts
        .headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|t| t.trim().to_string());
    bearer.or_else(|| {
        CookieJar::from_headers(&parts.headers)
            .get(COOKIE_NAME)
            .map(|c| c.value().to_string())
    })
}

async fn load_user(parts: &Parts, state: &AppState) -> Result<Option<User>, AppError> {
    let Some(token) = token_from_parts(parts) else {
        return Ok(None);
    };
    let Some(user_id) = jwt::decode(&token, &state.config.jwt_secret) else {
        return Ok(None);
    };
    let user = sqlx::query_as::<_, User>("select * from users where id = $1")
        .bind(user_id)
        .fetch_optional(&state.pool)
        .await?;
    Ok(user)
}

/// Requires a valid token for an existing user, else 401.
pub struct AuthUser(pub User);

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        load_user(parts, state)
            .await?
            .map(Self)
            .ok_or_else(AppError::unauthorized)
    }
}

/// Never fails on a bad token: it simply counts as anonymous.
pub struct MaybeUser(pub Option<User>);

impl FromRequestParts<AppState> for MaybeUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(Self(load_user(parts, state).await?))
    }
}
