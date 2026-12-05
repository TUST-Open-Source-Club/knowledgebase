//! 评论路由：文档内评论挂在 `/documents/{id}/comments`，其余挂在 `/comments`。

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
};

use crate::auth::CurrentUser;
use crate::dto::{CommentDto, CommentInput, CommentQuery, ReplyInput};
use crate::error::AppResult;
use crate::ids;
use crate::service;
use crate::state::AppState;

/// `/documents/{id}/comments` 路由，合并进 documents 路由。
pub fn document_router() -> Router<AppState> {
    Router::new().route("/{id}/comments", get(list).post(create))
}

/// `/comments` 路由。
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/{id}/replies", post(reply))
        .route("/{id}/resolve", post(resolve))
        .route("/{id}", axum::routing::delete(delete))
}

async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Query(query): Query<CommentQuery>,
) -> AppResult<Json<Vec<CommentDto>>> {
    let doc_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::comments::list_comments(&state, user.id, doc_id, &query).await?,
    ))
}

async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Json(input): Json<CommentInput>,
) -> AppResult<(StatusCode, Json<CommentDto>)> {
    let doc_id = ids::parse_id(&id, "id")?;
    let comment = service::comments::create_comment(&state, user.id, doc_id, input).await?;
    Ok((StatusCode::CREATED, Json(comment)))
}

async fn reply(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Json(input): Json<ReplyInput>,
) -> AppResult<(StatusCode, Json<CommentDto>)> {
    let comment_id = ids::parse_id(&id, "id")?;
    let comment = service::comments::create_reply(&state, user.id, comment_id, input).await?;
    Ok((StatusCode::CREATED, Json(comment)))
}

async fn resolve(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<Json<CommentDto>> {
    let comment_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::comments::resolve_comment(&state, user.id, comment_id).await?,
    ))
}

async fn delete(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    let comment_id = ids::parse_id(&id, "id")?;
    service::comments::delete_comment(&state, user.id, comment_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
