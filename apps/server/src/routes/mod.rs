//! 路由模块：新增业务模块时在 [`api_router`] 中挂载。

use axum::{Json, Router, http::StatusCode, response::IntoResponse};
use serde_json::json;

use crate::state::AppState;

pub mod auth;
pub mod comments;
pub mod documents;
pub mod health;
pub mod media;
pub mod search;
pub mod spaces;
pub mod users;

/// `/api/v1` 下的业务路由。
pub fn api_router() -> Router<AppState> {
    Router::new()
        .nest("/auth", auth::router())
        .nest("/users", users::router())
        .nest("/spaces", spaces::router())
        .nest(
            "/documents",
            documents::router().merge(comments::document_router()),
        )
        .nest("/comments", comments::router())
        .nest("/media", media::router())
        .nest("/search", search::router())
}

/// 未匹配路由的统一 404 响应（JSON，而不是纯文本）。
pub async fn not_found() -> impl IntoResponse {
    (
        StatusCode::NOT_FOUND,
        Json(json!({
            "error": {
                "code": "NOT_FOUND",
                "message": "接口不存在"
            }
        })),
    )
}
