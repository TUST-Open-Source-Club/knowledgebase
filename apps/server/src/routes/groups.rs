//! 空间权限组路由。

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, patch, post},
};

use crate::auth::CurrentUser;
use crate::dto::{
    AddGroupMemberInput, CreateSpaceGroupInput, SpaceGroupDto, UpdateSpaceGroupInput,
};
use crate::error::AppResult;
use crate::ids;
use crate::service;
use crate::state::AppState;

/// `/api/v1/spaces/{id}/groups` 路由。
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/{id}/groups", get(list).post(create))
        .route("/{id}/groups/{gid}", patch(update).delete(remove))
        .route("/{id}/groups/{gid}/members", post(add_member))
        .route(
            "/{id}/groups/{gid}/members/{user_id}",
            delete(remove_member),
        )
}

async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<Json<Vec<SpaceGroupDto>>> {
    let space_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::groups::list(&state, user.id, space_id).await?,
    ))
}

async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Json(input): Json<CreateSpaceGroupInput>,
) -> AppResult<(StatusCode, Json<SpaceGroupDto>)> {
    let space_id = ids::parse_id(&id, "id")?;
    let group = service::groups::create(&state, user.id, space_id, input).await?;
    Ok((StatusCode::CREATED, Json(group)))
}

async fn update(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, gid)): Path<(String, String)>,
    Json(input): Json<UpdateSpaceGroupInput>,
) -> AppResult<Json<SpaceGroupDto>> {
    let space_id = ids::parse_id(&id, "id")?;
    let group_id = ids::parse_id(&gid, "gid")?;
    Ok(Json(
        service::groups::update(&state, user.id, space_id, group_id, input).await?,
    ))
}

async fn remove(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, gid)): Path<(String, String)>,
) -> AppResult<StatusCode> {
    let space_id = ids::parse_id(&id, "id")?;
    let group_id = ids::parse_id(&gid, "gid")?;
    service::groups::delete(&state, user.id, space_id, group_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn add_member(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, gid)): Path<(String, String)>,
    Json(input): Json<AddGroupMemberInput>,
) -> AppResult<Json<SpaceGroupDto>> {
    let space_id = ids::parse_id(&id, "id")?;
    let group_id = ids::parse_id(&gid, "gid")?;
    Ok(Json(
        service::groups::add_member(&state, user.id, space_id, group_id, input).await?,
    ))
}

async fn remove_member(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, gid, user_id)): Path<(String, String, String)>,
) -> AppResult<Json<SpaceGroupDto>> {
    let space_id = ids::parse_id(&id, "id")?;
    let group_id = ids::parse_id(&gid, "gid")?;
    let target_id = ids::parse_id(&user_id, "user_id")?;
    Ok(Json(
        service::groups::remove_member(&state, user.id, space_id, group_id, target_id).await?,
    ))
}
