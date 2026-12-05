//! `/api/v1/users` 路由。

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch},
};
use serde::Deserialize;

use crate::auth::CurrentUser;
use crate::dto::{UpdateUserInput, UserBrief, UserDto};
use crate::error::AppResult;
use crate::ids;
use crate::service;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
struct SearchQuery {
    q: Option<String>,
}

/// 用户模块路由。
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/search", get(search))
        .route("/me", patch(update_me))
        .route("/{id}", get(get_user))
}

async fn get_user(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<Json<UserDto>> {
    let target = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::users::get_user(&state, target, user.id).await?,
    ))
}

async fn update_me(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<UpdateUserInput>,
) -> AppResult<Json<UserDto>> {
    Ok(Json(
        service::auth::update_profile(&state, user.id, input).await?,
    ))
}

async fn search(
    State(state): State<AppState>,
    _user: CurrentUser,
    Query(query): Query<SearchQuery>,
) -> AppResult<Json<Vec<UserBrief>>> {
    Ok(Json(
        service::users::search_users(&state, query.q.as_deref().unwrap_or("")).await?,
    ))
}
