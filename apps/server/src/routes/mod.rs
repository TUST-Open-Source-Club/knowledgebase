//! 路由模块：新增业务模块时在 [`api_router`] 中挂载。

use axum::{Json, Router, http::StatusCode, response::IntoResponse};
use serde_json::json;

use crate::state::AppState;

pub mod admin;
pub mod audit;
pub mod auth;
pub mod comments;
pub mod documents;
pub mod groups;
pub mod health;
pub mod media;
pub mod search;
pub mod share;
pub mod site;
pub mod spaces;
pub mod users;
pub mod ws;

/// `/api/v1` 下的业务路由。
pub fn api_router() -> Router<AppState> {
    Router::new()
        .nest("/auth", auth::router())
        .nest("/users", users::router())
        .nest(
            "/documents",
            documents::router()
                .merge(comments::document_router())
                .merge(share::document_router()),
        )
        .nest(
            "/spaces",
            spaces::router()
                .merge(share::space_router())
                .merge(groups::space_router())
                .merge(audit::space_router()),
        )
        .nest("/comments", comments::router())
        .nest("/media", media::router())
        .nest("/search", search::router())
        .nest("/public", share::public_router())
        .nest("/site", site::router())
        .nest("/admin", admin::router().merge(groups::admin_router()))
        .nest("/ws", ws::router())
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
