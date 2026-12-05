//! 公开分享路由：创建 / 撤销链接，以及无需登录的只读访问。

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
};

use crate::auth::CurrentUser;
use crate::dto::{
    PageQuery, PageResult, PublicDocumentDto, PublicSpaceDto, PublicSpaceSummary,
    SetSpacePublicInput, ShareLinkDto, SpacePublicDto,
};
use crate::error::AppResult;
use crate::ids;
use crate::service;
use crate::state::AppState;

/// 文档分享路由，合并进 documents 路由。
pub fn document_router() -> Router<AppState> {
    Router::new().route("/{id}/share", post(share_document).delete(revoke_document))
}

/// 空间分享路由，合并进 spaces 路由。
pub fn space_router() -> Router<AppState> {
    Router::new()
        .route("/{id}/share", post(share_space).delete(revoke_space))
        .route("/{id}/public", axum::routing::put(set_space_public))
}

/// 公开访问路由，不需要登录。
pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/documents/{token}", get(public_document))
        .route("/spaces", get(public_spaces))
        .route("/spaces/{token}", get(public_space))
        .route(
            "/spaces/{token}/documents/{doc_id}",
            get(public_space_document),
        )
}

async fn share_document(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<Json<ShareLinkDto>> {
    let doc_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::share::share_document(&state, user.id, doc_id).await?,
    ))
}

async fn revoke_document(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    let doc_id = ids::parse_id(&id, "id")?;
    service::share::revoke_document_share(&state, user.id, doc_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn share_space(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<Json<ShareLinkDto>> {
    let space_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::share::share_space(&state, user.id, space_id).await?,
    ))
}

async fn revoke_space(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    let space_id = ids::parse_id(&id, "id")?;
    service::share::revoke_space_share(&state, user.id, space_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn set_space_public(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Json(input): Json<SetSpacePublicInput>,
) -> AppResult<Json<SpacePublicDto>> {
    let space_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::share::set_space_public(&state, user.id, space_id, input).await?,
    ))
}

async fn public_spaces(
    State(state): State<AppState>,
    Query(query): Query<PageQuery>,
) -> AppResult<Json<PageResult<PublicSpaceSummary>>> {
    Ok(Json(service::share::public_spaces(&state, &query).await?))
}

async fn public_document(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> AppResult<Json<PublicDocumentDto>> {
    Ok(Json(service::share::public_document(&state, &token).await?))
}

async fn public_space(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> AppResult<Json<PublicSpaceDto>> {
    Ok(Json(service::share::public_space(&state, &token).await?))
}

async fn public_space_document(
    State(state): State<AppState>,
    Path((token, doc_id)): Path<(String, String)>,
) -> AppResult<Json<PublicDocumentDto>> {
    let doc_id = ids::parse_id(&doc_id, "doc_id")?;
    Ok(Json(
        service::share::public_space_document(&state, &token, doc_id).await?,
    ))
}
