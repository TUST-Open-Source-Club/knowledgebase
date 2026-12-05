//! 访问令牌与请求级用户身份。
//!
//! 访问令牌使用 JWT（HS256），载荷含 `sub`（用户 ID）、`tv`（token_version）
//! 与过期时间。鉴权提取器在每次请求时校验签名、账号状态与 token_version，
//! 确保改密码 / 禁用账号后旧令牌立即失效。

use axum::extract::FromRequestParts;
use axum::http::header::{AUTHORIZATION, COOKIE};
use axum::http::request::Parts;
use chrono::Utc;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use sea_orm::EntityTrait;
use serde::{Deserialize, Serialize};

use crate::config::AppConfig;
use crate::entities::user;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

/// JWT 载荷。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    /// 用户 ID（字符串，避免前端精度问题）。
    pub sub: String,
    /// 签发时的 `users.token_version`。
    pub tv: i32,
    /// 过期时间（Unix 秒）。
    pub exp: usize,
    /// 签发时间（Unix 秒）。
    pub iat: usize,
}

/// 已通过鉴权的当前用户。
#[derive(Debug, Clone, Copy)]
pub struct CurrentUser {
    /// 用户 ID。
    pub id: i64,
    /// 令牌中的 token_version（已与数据库比对）。
    pub token_version: i32,
}

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token =
            bearer_token(parts).ok_or_else(|| AppError::Unauthorized("请先登录".to_owned()))?;
        let claims = decode_access_token(&state.config, token)?;
        let user_id = claims
            .sub
            .parse::<i64>()
            .map_err(|_| AppError::Unauthorized("登录状态无效，请重新登录".to_owned()))?;

        let user = user::Entity::find_by_id(user_id)
            .one(state.db())
            .await?
            .ok_or_else(|| AppError::Unauthorized("登录状态无效，请重新登录".to_owned()))?;

        if user.is_disabled {
            return Err(AppError::AccountDisabled);
        }
        if user.token_version != claims.tv {
            return Err(AppError::Unauthorized(
                "登录状态已失效，请重新登录".to_owned(),
            ));
        }

        Ok(Self {
            id: user_id,
            token_version: claims.tv,
        })
    }
}

/// 可选的当前用户：未登录时返回 `None`，用于公开但可携带身份的接口。
#[derive(Debug, Clone, Copy)]
pub struct OptionalCurrentUser(pub Option<CurrentUser>);

impl FromRequestParts<AppState> for OptionalCurrentUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        // 媒体读取允许从 Cookie 取访问令牌，便于 <img> / <a> 等浏览器原生请求；
        // 状态变更接口仍只接受 Authorization: Bearer，避免 CSRF。
        let token = bearer_token(parts).or_else(|| cookie_token(parts));
        let Some(token) = token else {
            return Ok(Self(None));
        };
        match authenticate(state, token).await {
            Ok(user) => Ok(Self(Some(user))),
            Err(AppError::Unauthorized(_) | AppError::AccountDisabled) => Ok(Self(None)),
            Err(error) => Err(error),
        }
    }
}

/// 校验令牌并读取用户，统一检查 token_version 与禁用状态。
async fn authenticate(state: &AppState, token: &str) -> AppResult<CurrentUser> {
    let claims = decode_access_token(&state.config, token)?;
    let user_id = claims
        .sub
        .parse::<i64>()
        .map_err(|_| AppError::Unauthorized("登录状态无效，请重新登录".to_owned()))?;

    let user = user::Entity::find_by_id(user_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::Unauthorized("登录状态无效，请重新登录".to_owned()))?;

    if user.is_disabled {
        return Err(AppError::AccountDisabled);
    }
    if user.token_version != claims.tv {
        return Err(AppError::Unauthorized(
            "登录状态已失效，请重新登录".to_owned(),
        ));
    }

    Ok(CurrentUser {
        id: user_id,
        token_version: claims.tv,
    })
}

/// 从 `Authorization: Bearer <token>` 中取出令牌。
pub fn bearer_token(parts: &Parts) -> Option<&str> {
    let value = parts.headers.get(AUTHORIZATION)?.to_str().ok()?;
    value
        .strip_prefix("Bearer ")
        .map(str::trim)
        .filter(|token| !token.is_empty())
}

/// 从 Cookie 中读取媒体只读访问令牌。
fn cookie_token(parts: &Parts) -> Option<&str> {
    let cookies = parts.headers.get(COOKIE)?.to_str().ok()?;
    cookies.split(';').find_map(|pair| {
        let (name, value) = pair.trim().split_once('=')?;
        (name == "kb_access_token")
            .then_some(value)
            .filter(|value| !value.is_empty())
    })
}

/// 签发访问令牌。
pub fn issue_access_token(
    config: &AppConfig,
    user_id: i64,
    token_version: i32,
) -> AppResult<String> {
    let now = Utc::now().timestamp();
    let claims = Claims {
        sub: user_id.to_string(),
        tv: token_version,
        exp: (now + config.access_token_ttl_secs) as usize,
        iat: now as usize,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(config.jwt_secret.as_bytes()),
    )
    .map_err(|error| AppError::Internal(anyhow::anyhow!("签发访问令牌失败: {error}")))
}

/// 校验并解析访问令牌。
pub fn decode_access_token(config: &AppConfig, token: &str) -> AppResult<Claims> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.validate_exp = true;
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(config.jwt_secret.as_bytes()),
        &validation,
    )
    .map(|data| data.claims)
    .map_err(|_| AppError::Unauthorized("Token 已失效，请重新登录".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_token_roundtrip() {
        let config = AppConfig::for_testing("sqlite::memory:");
        let token = issue_access_token(&config, 42, 3).unwrap();
        let claims = decode_access_token(&config, &token).unwrap();
        assert_eq!(claims.sub, "42");
        assert_eq!(claims.tv, 3);
    }

    #[test]
    fn token_signed_with_other_secret_is_rejected() {
        let config = AppConfig::for_testing("sqlite::memory:");
        let token = issue_access_token(&config, 42, 0).unwrap();
        let mut other = config.clone();
        other.jwt_secret = "another-secret".to_owned();
        assert!(decode_access_token(&other, &token).is_err());
    }
}
