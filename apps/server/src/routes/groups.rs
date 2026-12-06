//! 全局用户组、组成员与空间组授权路由。

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, patch, post},
};

use crate::auth::CurrentUser;
use crate::dto::{
    AddUserGroupMemberInput, CreateUserGroupInput, GrantSpaceGroupInput, SpaceGroupGrantDto,
    UpdateUserGroupInput, UserGroupDetailDto, UserGroupDto,
};
use crate::error::AppResult;
use crate::ids;
use crate::service;
use crate::state::AppState;

/// `/api/v1/admin/groups` 路由（站点管理员）。
pub fn admin_router() -> Router<AppState> {
    Router::new()
        .route("/groups", get(list_groups).post(create_group))
        .route("/groups/{id}", patch(update_group).delete(delete_group))
        .route("/groups/{id}", get(group_detail))
        .route("/groups/{id}/members", post(add_group_member))
        .route(
            "/groups/{id}/members/{user_id}",
            delete(remove_group_member),
        )
}

/// `/api/v1/spaces/{id}/group-grants` 路由。
pub fn space_router() -> Router<AppState> {
    Router::new()
        .route(
            "/{id}/group-grants",
            get(list_space_grants).post(grant_space_group),
        )
        .route("/{id}/group-grants/{group_id}", delete(revoke_space_group))
}

async fn list_groups(
    State(state): State<AppState>,
    user: CurrentUser,
) -> AppResult<Json<Vec<UserGroupDto>>> {
    Ok(Json(service::groups::list_groups(&state, user.id).await?))
}

async fn group_detail(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<Json<UserGroupDetailDto>> {
    let group_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::groups::group_detail(&state, user.id, group_id).await?,
    ))
}

async fn create_group(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<CreateUserGroupInput>,
) -> AppResult<(StatusCode, Json<UserGroupDto>)> {
    Ok((
        StatusCode::CREATED,
        Json(service::groups::create_group(&state, user.id, input).await?),
    ))
}

async fn update_group(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Json(input): Json<UpdateUserGroupInput>,
) -> AppResult<Json<UserGroupDto>> {
    let group_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::groups::update_group(&state, user.id, group_id, input).await?,
    ))
}

async fn delete_group(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    let group_id = ids::parse_id(&id, "id")?;
    service::groups::delete_group(&state, user.id, group_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn add_group_member(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Json(input): Json<AddUserGroupMemberInput>,
) -> AppResult<Json<UserGroupDetailDto>> {
    let group_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::groups::add_group_member(&state, user.id, group_id, input).await?,
    ))
}

async fn remove_group_member(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, user_id)): Path<(String, String)>,
) -> AppResult<Json<UserGroupDetailDto>> {
    let group_id = ids::parse_id(&id, "id")?;
    let target_id = ids::parse_id(&user_id, "user_id")?;
    Ok(Json(
        service::groups::remove_group_member(&state, user.id, group_id, target_id).await?,
    ))
}

async fn list_space_grants(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<Json<Vec<SpaceGroupGrantDto>>> {
    let space_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::groups::list_space_grants(&state, user.id, space_id).await?,
    ))
}

async fn grant_space_group(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Json(input): Json<GrantSpaceGroupInput>,
) -> AppResult<Json<SpaceGroupGrantDto>> {
    let space_id = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::groups::grant_space_group(&state, user.id, space_id, input).await?,
    ))
}

async fn revoke_space_group(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, group_id)): Path<(String, String)>,
) -> AppResult<StatusCode> {
    let space_id = ids::parse_id(&id, "id")?;
    let group_id = ids::parse_id(&group_id, "group_id")?;
    service::groups::revoke_space_group(&state, user.id, space_id, group_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
