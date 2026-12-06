//! `/api/v1/auth` 路由。

use std::time::Duration;

use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde_json::json;

use crate::auth::CurrentUser;
use crate::dto::{
    AuthResponse, AuthTokens, ChangePasswordInput, LoginInput, RegisterInput, TotpCodeInput,
    TwoFactorLoginInput, UserDto,
};
use crate::error::AppResult;
use crate::service;
use crate::state::AppState;

/// 认证模块路由。
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/login/2fa", post(login_2fa))
        .route("/refresh", post(refresh))
        .route("/logout", post(logout))
        .route("/me", get(me))
        .route("/password", post(change_password))
        .route("/totp/setup", post(totp_setup))
        .route("/totp/enable", post(totp_enable))
        .route("/totp/disable", post(totp_disable))
}

async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<RegisterInput>,
) -> AppResult<(StatusCode, Json<AuthResponse>)> {
    state.rate_limiter().check(
        &format!("register:{}", input.email.trim().to_lowercase()),
        5,
        Duration::from_secs(60),
    )?;
    let response = service::auth::register(&state, input, user_agent(&headers)).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<LoginInput>,
) -> AppResult<Json<AuthResponse>> {
    state.rate_limiter().check(
        &format!("login:{}", input.email.trim().to_lowercase()),
        5,
        Duration::from_secs(60),
    )?;
    let response = service::auth::login(&state, input, user_agent(&headers)).await?;
    Ok(Json(response))
}

async fn login_2fa(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<TwoFactorLoginInput>,
) -> AppResult<Json<AuthResponse>> {
    state.rate_limiter().check(
        &format!("2fa:{}", input.challenge_id),
        10,
        Duration::from_secs(60),
    )?;
    let response = service::auth::login_2fa(&state, input, user_agent(&headers)).await?;
    Ok(Json(response))
}

async fn refresh(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<crate::dto::RefreshInput>,
) -> AppResult<Json<AuthTokens>> {
    let tokens = service::auth::refresh(&state, input.refresh_token, user_agent(&headers)).await?;
    Ok(Json(tokens))
}

async fn logout(State(state): State<AppState>, user: CurrentUser) -> AppResult<StatusCode> {
    service::auth::logout(&state, user.id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn me(State(state): State<AppState>, user: CurrentUser) -> AppResult<Json<UserDto>> {
    Ok(Json(service::auth::me(&state, user.id).await?))
}

async fn change_password(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<ChangePasswordInput>,
) -> AppResult<StatusCode> {
    service::auth::change_password(&state, user.id, input).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn totp_setup(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<crate::dto::TotpSetupInput>,
) -> AppResult<Json<serde_json::Value>> {
    let (secret, otpauth_url) = service::auth::totp_setup(&state, user.id, input.secret).await?;
    Ok(Json(
        json!({ "secret": secret, "otpauth_url": otpauth_url }),
    ))
}

async fn totp_enable(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<TotpCodeInput>,
) -> AppResult<StatusCode> {
    service::auth::totp_enable(&state, user.id, &input.code).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn totp_disable(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<TotpCodeInput>,
) -> AppResult<StatusCode> {
    service::auth::totp_disable(&state, user.id, &input.code).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn user_agent(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}
