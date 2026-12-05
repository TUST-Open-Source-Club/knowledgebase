//! `/api/v1/spaces` 路由（空间、成员、空间文档列表、回收站）。

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, patch},
};

use crate::auth::CurrentUser;
use crate::dto::{
    AddMemberInput, CreateDocumentInput, DocumentListQuery, DocumentMetaDto, PageQuery, PageResult,
    SpaceDto, SpaceInput, SpaceMemberDto, SpacePatchInput, UpdateMemberInput,
};
use crate::error::AppResult;
use crate::ids;
use crate::service;
use crate::state::AppState;

/// 空间模块路由。
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_spaces).post(create_space))
        .route(
            "/{id}",
            get(get_space).patch(update_space).delete(delete_space),
        )
        .route("/{id}/members", get(list_members).post(add_member))
        .route(
            "/{id}/members/{user_id}",
            patch(update_member).delete(remove_member),
        )
        .route("/{id}/documents", get(list_documents).post(create_document))
        .route("/{id}/trash", get(list_trash))
}

async fn list_spaces(
    State(state): State<AppState>,
    user: CurrentUser,
    Query(query): Query<PageQuery>,
) -> AppResult<Json<PageResult<SpaceDto>>> {
    Ok(Json(
        service::spaces::list_spaces(&state, user.id, &query).await?,
    ))
}

async fn create_space(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<SpaceInput>,
) -> AppResult<(StatusCode, Json<SpaceDto>)> {
    let space = service::spaces::create_space(&state, user.id, input).await?;
    Ok((StatusCode::CREATED, Json(space)))
}

async fn get_space(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<Json<SpaceDto>> {
    let space_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::spaces::get_space(&state, user.id, space_id).await?,
    ))
}

async fn update_space(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Json(input): Json<SpacePatchInput>,
) -> AppResult<Json<SpaceDto>> {
    let space_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::spaces::update_space(&state, user.id, space_id, input).await?,
    ))
}

async fn delete_space(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    let space_id = ids::parse_id(&id, "id")?;
    service::spaces::delete_space(&state, user.id, space_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_members(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Query(query): Query<PageQuery>,
) -> AppResult<Json<PageResult<SpaceMemberDto>>> {
    let space_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::spaces::list_members(&state, user.id, space_id, &query).await?,
    ))
}

async fn add_member(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Json(input): Json<AddMemberInput>,
) -> AppResult<(StatusCode, Json<SpaceMemberDto>)> {
    let space_id = ids::parse_id(&id, "id")?;
    let member = service::spaces::add_member(&state, user.id, space_id, input).await?;
    Ok((StatusCode::CREATED, Json(member)))
}

async fn update_member(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, target_id)): Path<(String, String)>,
    Json(input): Json<UpdateMemberInput>,
) -> AppResult<Json<SpaceMemberDto>> {
    let space_id = ids::parse_id(&id, "id")?;
    let target_id = ids::parse_id(&target_id, "user_id")?;
    Ok(Json(
        service::spaces::update_member(&state, user.id, space_id, target_id, input).await?,
    ))
}

async fn remove_member(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, target_id)): Path<(String, String)>,
) -> AppResult<StatusCode> {
    let space_id = ids::parse_id(&id, "id")?;
    let target_id = ids::parse_id(&target_id, "user_id")?;
    service::spaces::remove_member(&state, user.id, space_id, target_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_documents(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Query(query): Query<DocumentListQuery>,
) -> AppResult<Json<PageResult<DocumentMetaDto>>> {
    let space_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::documents::list_documents(&state, user.id, space_id, &query).await?,
    ))
}

async fn create_document(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Json(input): Json<CreateDocumentInput>,
) -> AppResult<(StatusCode, Json<DocumentMetaDto>)> {
    let space_id = ids::parse_id(&id, "id")?;
    let document = service::documents::create_document(&state, user.id, space_id, input).await?;
    Ok((StatusCode::CREATED, Json(document)))
}

async fn list_trash(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Query(query): Query<PageQuery>,
) -> AppResult<Json<PageResult<DocumentMetaDto>>> {
    let space_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::documents::list_trash(&state, user.id, space_id, &query).await?,
    ))
}
