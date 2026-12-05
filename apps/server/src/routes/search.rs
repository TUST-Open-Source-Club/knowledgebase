//! `/api/v1/search` 路由。

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};

use crate::auth::CurrentUser;
use crate::dto::{PageResult, SearchHit, SearchQuery};
use crate::error::AppResult;
use crate::service;
use crate::state::AppState;

/// 搜索路由。
pub fn router() -> Router<AppState> {
    Router::new().route("/", get(search))
}

async fn search(
    State(state): State<AppState>,
    user: CurrentUser,
    Query(query): Query<SearchQuery>,
) -> AppResult<Json<PageResult<SearchHit>>> {
    let page_query = query.page_query();
    Ok(Json(
        service::search::search(
            &state,
            user.id,
            query.q.as_deref().unwrap_or(""),
            query.space_id.as_deref(),
            &page_query,
        )
        .await?,
    ))
}
