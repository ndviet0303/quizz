use std::time::Duration;

use axum::{
    Json, Router,
    extract::State,
    http::{HeaderName, HeaderValue, StatusCode, header::SET_COOKIE},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::json;

use crate::{
    AppState,
    auth::{
        extractor::{AuthUser, COOKIE_NAME},
        jwt::{self, TOKEN_TTL_SECS},
        password,
    },
    error::{AppError, AppResult},
    extract::{ApiJson, ClientIp},
    models::User,
};

const RATE_LIMIT: usize = 10;
const RATE_WINDOW: Duration = Duration::from_secs(60);

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/logout", post(logout))
        .route("/me", get(me))
}

#[derive(Deserialize)]
struct RegisterBody {
    email: String,
    password: String,
    display_name: Option<String>,
}

#[derive(Deserialize)]
struct LoginBody {
    email: String,
    password: String,
}

fn rate_limit(state: &AppState, scope: &str, ip: &str) -> AppResult<()> {
    let r = state
        .limiter
        .check(&format!("{scope}:{ip}"), RATE_LIMIT, RATE_WINDOW);
    if r.allowed {
        Ok(())
    } else {
        Err(AppError::RateLimited {
            retry_after_secs: r.retry_after_secs,
        })
    }
}

fn set_cookie(value: &str, max_age: i64, secure: bool) -> (HeaderName, HeaderValue) {
    let secure = if secure { "; Secure" } else { "" };
    let header =
        format!("{COOKIE_NAME}={value}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age}{secure}");
    (
        SET_COOKIE,
        HeaderValue::from_str(&header).expect("cookie header is ASCII"),
    )
}

fn session_response(status: StatusCode, user: User, state: &AppState) -> Response {
    let token = jwt::issue(user.id, &state.config.jwt_secret);
    let cookie = set_cookie(&token, TOKEN_TTL_SECS, state.config.cookie_secure);
    (
        status,
        [cookie],
        Json(json!({"user": user, "token": token})),
    )
        .into_response()
}

async fn register(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    ApiJson(body): ApiJson<RegisterBody>,
) -> AppResult<Response> {
    rate_limit(&state, "register", &ip)?;

    let trimmed = body.email.trim();
    let valid_email = trimmed
        .split_once('@')
        .is_some_and(|(local, domain)| !local.is_empty() && domain.contains('.'));
    if !valid_email {
        return Err(AppError::validation("Email không hợp lệ."));
    }
    let len = body.password.chars().count();
    if !(8..=128).contains(&len) {
        return Err(AppError::validation("Mật khẩu phải có từ 8 đến 128 ký tự."));
    }
    let display_name = body
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| trimmed.split('@').next().unwrap_or(trimmed))
        .to_string();

    let hash = password::hash(&body.password)?;
    let inserted = sqlx::query_as::<_, User>(
        "insert into users (email, password_hash, display_name) values ($1, $2, $3) returning *",
    )
    .bind(trimmed.to_lowercase())
    .bind(hash)
    .bind(display_name)
    .fetch_one(&state.pool)
    .await;

    match inserted {
        Ok(user) => Ok(session_response(StatusCode::CREATED, user, &state)),
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            Err(AppError::conflict("Email này đã được đăng ký."))
        }
        Err(e) => Err(e.into()),
    }
}

async fn login(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    ApiJson(body): ApiJson<LoginBody>,
) -> AppResult<Response> {
    rate_limit(&state, "login", &ip)?;

    let user = sqlx::query_as::<_, User>("select * from users where lower(email) = $1")
        .bind(body.email.trim().to_lowercase())
        .fetch_optional(&state.pool)
        .await?;
    match user {
        Some(u) if password::verify(&body.password, &u.password_hash) => {
            Ok(session_response(StatusCode::OK, u, &state))
        }
        _ => Err(AppError::Unauthorized(
            "Email hoặc mật khẩu không đúng.".into(),
        )),
    }
}

async fn logout(State(state): State<AppState>) -> Response {
    (
        StatusCode::NO_CONTENT,
        [set_cookie("", 0, state.config.cookie_secure)],
    )
        .into_response()
}

async fn me(AuthUser(user): AuthUser) -> Json<User> {
    Json(user)
}
