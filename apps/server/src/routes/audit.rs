//! 空间审计日志路由。

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::get,
};

use crate::auth::CurrentUser;
use crate::dto::{AuditLogDto, PageQuery, PageResult};
use crate::error::AppResult;
use crate::ids;
use crate::service;
use crate::state::AppState;

/// `/spaces/{id}/audit` 路由，合并进 spaces 路由。
pub fn space_router() -> Router<AppState> {
    Router::new().route("/{id}/audit", get(list))
}

async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Query(query): Query<PageQuery>,
) -> AppResult<Json<PageResult<AuditLogDto>>> {
    let space_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::audit::list(&state, user.id, space_id, &query).await?,
    ))
}
