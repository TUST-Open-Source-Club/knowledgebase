//! 统一错误模型：业务错误 → HTTP 状态码 + 契约约定的稳定错误码。
//!
//! 响应体固定为：
//! ```json
//! { "error": { "code": "NOT_FOUND", "message": "文档不存在", "details": {} } }
//! ```
//! `code` 使用 `docs/api.md` §1.3 定义的大写枚举；
//! 前端与 SDK 依赖 `code` 做判断，`message` 仅用于展示与日志。

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use serde_json::{Value, json};
use thiserror::Error;

/// 字段级校验错误。
#[derive(Debug, Serialize)]
pub struct FieldError {
    /// 出错的字段名。
    pub field: String,
    /// 面向用户的错误说明。
    pub message: String,
}

impl FieldError {
    /// 构造一个字段级错误。
    pub fn new(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
        }
    }
}

/// 应用层统一错误类型。
#[derive(Debug, Error)]
pub enum AppError {
    /// 参数校验失败（400）。
    #[error("请求参数校验失败")]
    Validation(Vec<FieldError>),
    /// 未认证或凭证失效（401）。
    #[error("{0}")]
    Unauthorized(String),
    /// 需要第二步 TOTP 验证（401），`details.challenge_id` 指向一次性挑战。
    #[error("需要两步验证")]
    TwoFactorRequired(String),
    /// 已认证但无权限（403）。
    #[error("{0}")]
    Forbidden(String),
    /// 账号被禁用（403）。
    #[error("账号已被禁用")]
    AccountDisabled,
    /// 资源不存在或不可见（404）。越权访问不可见资源时也使用该错误。
    #[error("{0}")]
    NotFound(String),
    /// 资源冲突，例如标题重名、乐观锁版本不一致（409）。
    #[error("{0}")]
    Conflict(String),
    /// 资源冲突并携带结构化上下文（409），例如服务端最新 `revision`。
    #[error("{0}")]
    ConflictWithDetails(String, Value),
    /// 触发限流（429）。
    #[error("{0}")]
    RateLimited(String),
    /// 服务内部错误（500），细节只写日志，不返回给客户端。
    #[error("服务器内部错误")]
    Internal(#[from] anyhow::Error),
}

impl AppError {
    /// 稳定的机器可读错误码。
    pub fn code(&self) -> &'static str {
        match self {
            Self::Validation(_) => "VALIDATION_FAILED",
            Self::Unauthorized(_) => "UNAUTHORIZED",
            Self::TwoFactorRequired(_) => "TWO_FACTOR_REQUIRED",
            Self::Forbidden(_) => "FORBIDDEN",
            Self::AccountDisabled => "ACCOUNT_DISABLED",
            Self::NotFound(_) => "NOT_FOUND",
            Self::Conflict(_) | Self::ConflictWithDetails(_, _) => "CONFLICT",
            Self::RateLimited(_) => "RATE_LIMITED",
            Self::Internal(_) => "INTERNAL",
        }
    }

    /// 对应的 HTTP 状态码。
    pub fn status(&self) -> StatusCode {
        match self {
            Self::Validation(_) => StatusCode::BAD_REQUEST,
            Self::Unauthorized(_) | Self::TwoFactorRequired(_) => StatusCode::UNAUTHORIZED,
            Self::Forbidden(_) | Self::AccountDisabled => StatusCode::FORBIDDEN,
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::Conflict(_) | Self::ConflictWithDetails(_, _) => StatusCode::CONFLICT,
            Self::RateLimited(_) => StatusCode::TOO_MANY_REQUESTS,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// 结构化错误上下文；没有时返回 `None`。
    fn details(&self) -> Option<Value> {
        match self {
            Self::Validation(fields) => Some(json!({ "fields": fields })),
            Self::TwoFactorRequired(challenge_id) => Some(json!({ "challenge_id": challenge_id })),
            Self::ConflictWithDetails(_, details) => Some(details.clone()),
            _ => None,
        }
    }
}

/// 错误响应体。
#[derive(Debug, Serialize)]
struct ErrorBody {
    code: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<Value>,
}

#[derive(Debug, Serialize)]
struct ErrorResponse {
    error: ErrorBody,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = self.status();
        let code = self.code();
        let message = self.to_string();
        let details = self.details();

        if status.is_server_error() {
            tracing::error!(error = ?self, status = status.as_u16(), "request failed");
        } else {
            tracing::debug!(status = status.as_u16(), code, "request rejected");
        }

        let body = Json(ErrorResponse {
            error: ErrorBody {
                code,
                message,
                details,
            },
        });

        (status, body).into_response()
    }
}

impl From<sea_orm::DbErr> for AppError {
    fn from(error: sea_orm::DbErr) -> Self {
        Self::Internal(anyhow::Error::new(error))
    }
}

impl From<serde_json::Error> for AppError {
    fn from(error: serde_json::Error) -> Self {
        Self::Internal(anyhow::Error::new(error))
    }
}

impl From<std::io::Error> for AppError {
    fn from(error: std::io::Error) -> Self {
        Self::Internal(anyhow::Error::new(error))
    }
}

/// 业务处理函数的返回类型别名。
pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_errors_keep_status_and_code() {
        let error = AppError::NotFound("文档不存在".to_owned());
        assert_eq!(error.status(), StatusCode::NOT_FOUND);
        assert_eq!(error.code(), "NOT_FOUND");
    }

    #[test]
    fn internal_errors_do_not_leak_details() {
        let error = AppError::Internal(anyhow::anyhow!("连接池耗尽，密码是 hunter2"));
        assert_eq!(error.to_string(), "服务器内部错误");
        assert_eq!(error.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(error.code(), "INTERNAL");
    }

    #[test]
    fn validation_errors_should_return_400() {
        let error = AppError::Validation(vec![FieldError::new("email", "邮箱格式不正确")]);
        assert_eq!(error.to_string(), "请求参数校验失败");
        assert_eq!(error.status(), StatusCode::BAD_REQUEST);
        assert_eq!(error.code(), "VALIDATION_FAILED");
    }

    #[tokio::test]
    async fn existing_errors_keep_contract_shape() {
        let cases = [
            (
                AppError::Validation(vec![FieldError::new("email", "邮箱格式不正确")]),
                StatusCode::BAD_REQUEST,
                "VALIDATION_FAILED",
                "请求参数校验失败",
            ),
            (
                AppError::Unauthorized("请先登录".to_owned()),
                StatusCode::UNAUTHORIZED,
                "UNAUTHORIZED",
                "请先登录",
            ),
            (
                AppError::TwoFactorRequired("challenge-1".to_owned()),
                StatusCode::UNAUTHORIZED,
                "TWO_FACTOR_REQUIRED",
                "需要两步验证",
            ),
            (
                AppError::Forbidden("没有权限".to_owned()),
                StatusCode::FORBIDDEN,
                "FORBIDDEN",
                "没有权限",
            ),
            (
                AppError::AccountDisabled,
                StatusCode::FORBIDDEN,
                "ACCOUNT_DISABLED",
                "账号已被禁用",
            ),
            (
                AppError::NotFound("文档不存在".to_owned()),
                StatusCode::NOT_FOUND,
                "NOT_FOUND",
                "文档不存在",
            ),
            (
                AppError::Conflict("文档已存在".to_owned()),
                StatusCode::CONFLICT,
                "CONFLICT",
                "文档已存在",
            ),
            (
                AppError::RateLimited("请求过于频繁".to_owned()),
                StatusCode::TOO_MANY_REQUESTS,
                "RATE_LIMITED",
                "请求过于频繁",
            ),
            (
                AppError::Internal(anyhow::anyhow!("服务器内部错误")),
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL",
                "服务器内部错误",
            ),
        ];

        for (error, expected_status, expected_code, expected_message) in cases {
            assert_eq!(error.status(), expected_status);
            assert_eq!(error.code(), expected_code);
            let response = error.into_response();
            assert_eq!(response.status(), expected_status);
            let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024)
                .await
                .expect("响应体应该可以读取");

            let actual: Value = serde_json::from_slice(&bytes).expect("响应体应该是合法的 JSON");
            assert_eq!(actual["error"]["code"], expected_code);
            assert_eq!(actual["error"]["message"], expected_message);
        }
    }

    #[tokio::test]
    async fn validation_errors_include_details() {
        let error = AppError::Validation(vec![
            FieldError::new("email", "邮箱格式不正确"),
            FieldError::new("password", "密码至少 8 位"),
        ]);
        let response = error.into_response();
        let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024)
            .await
            .expect("响应体应该可以读取");
        let actual: Value = serde_json::from_slice(&bytes).expect("响应体应该是合法的 JSON");
        assert_eq!(actual["error"]["code"], "VALIDATION_FAILED");
        assert_eq!(actual["error"]["details"]["fields"][0]["field"], "email");
        assert_eq!(actual["error"]["details"]["fields"][1]["field"], "password");
    }
}
