//! 空间权限组：READ / WRITE / MANAGE 三档，成员必须是空间成员。
//!
//! 最终空间角色 = max(直接成员角色, 所有权限组授予的最高角色)：
//! READ -> VIEWER，WRITE -> EDITOR，MANAGE -> ADMIN。

use std::collections::HashSet;

use chrono::Utc;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, QueryOrder, Set};

use crate::dto::{
    AddGroupMemberInput, CreateSpaceGroupInput, SpaceGroupDto, SpaceGroupMemberDto, SpaceRole,
    UpdateSpaceGroupInput, UserBrief,
};
use crate::entities::{space_group, space_group_member, user};
use crate::error::{AppError, AppResult};
use crate::ids;
use crate::service::{audit, permissions};
use crate::state::AppState;

pub fn permission_to_role(permission: &str) -> Option<SpaceRole> {
    match permission.trim().to_ascii_uppercase().as_str() {
        "READ" => Some(SpaceRole::Viewer),
        "WRITE" => Some(SpaceRole::Editor),
        "MANAGE" => Some(SpaceRole::Admin),
        _ => None,
    }
}

fn normalize_permission(permission: &str) -> AppResult<String> {
    let value = permission.trim().to_ascii_uppercase();
    if permission_to_role(&value).is_none() {
        return Err(crate::validation::invalid(
            "permission",
            "权限只能是 READ / WRITE / MANAGE",
        ));
    }
    Ok(value)
}

fn normalize_name(name: &str) -> AppResult<String> {
    let name = name.trim();
    if name.chars().count() < 2 || name.chars().count() > 64 {
        return Err(crate::validation::invalid(
            "name",
            "权限组名称需为 2～64 个字符",
        ));
    }
    Ok(name.to_owned())
}

/// 列出空间权限组及成员。
pub async fn list(state: &AppState, user_id: i64, space_id: i64) -> AppResult<Vec<SpaceGroupDto>> {
    permissions::require_member(state.db(), space_id, user_id).await?;
    let groups = space_group::Entity::find()
        .filter(space_group::Column::SpaceId.eq(space_id))
        .order_by_asc(space_group::Column::CreatedAt)
        .all(state.db())
        .await?;
    let mut result = Vec::with_capacity(groups.len());
    for group in groups {
        result.push(group_dto(state, &group).await?);
    }
    Ok(result)
}

/// 创建权限组。
pub async fn create(
    state: &AppState,
    user_id: i64,
    space_id: i64,
    input: CreateSpaceGroupInput,
) -> AppResult<SpaceGroupDto> {
    permissions::require_role(state.db(), space_id, user_id, SpaceRole::Admin).await?;
    let name = normalize_name(&input.name)?;
    let permission = normalize_permission(&input.permission)?;
    if space_group::Entity::find()
        .filter(space_group::Column::SpaceId.eq(space_id))
        .filter(space_group::Column::Name.eq(&name))
        .one(state.db())
        .await?
        .is_some()
    {
        return Err(AppError::Conflict("同名权限组已存在".to_owned()));
    }
    let now = Utc::now().fixed_offset();
    let model = space_group::ActiveModel {
        id: Set(ids::next_id()),
        space_id: Set(space_id),
        name: Set(name),
        permission: Set(permission),
        created_by: Set(user_id),
        created_at: Set(now),
        updated_at: Set(now),
    }
    .insert(state.db())
    .await?;
    audit::record(
        state,
        space_id,
        user_id,
        "group.create",
        "space_group",
        Some(model.id),
        serde_json::json!({ "name": model.name, "permission": model.permission }),
    )
    .await;
    group_dto(state, &model).await
}

/// 修改权限组名称 / 权限级别。
pub async fn update(
    state: &AppState,
    user_id: i64,
    space_id: i64,
    group_id: i64,
    input: UpdateSpaceGroupInput,
) -> AppResult<SpaceGroupDto> {
    permissions::require_role(state.db(), space_id, user_id, SpaceRole::Admin).await?;
    let group = find_group(state, space_id, group_id).await?;
    let name = match input.name {
        Some(value) => Some(normalize_name(&value)?),
        None => None,
    };
    let permission = match input.permission {
        Some(value) => Some(normalize_permission(&value)?),
        None => None,
    };
    if let Some(name) = name.as_deref()
        && space_group::Entity::find()
            .filter(space_group::Column::SpaceId.eq(space_id))
            .filter(space_group::Column::Name.eq(name))
            .filter(space_group::Column::Id.ne(group_id))
            .one(state.db())
            .await?
            .is_some()
    {
        return Err(AppError::Conflict("同名权限组已存在".to_owned()));
    }

    let mut active: space_group::ActiveModel = group.into();
    if let Some(name) = name {
        active.name = Set(name);
    }
    if let Some(permission) = permission {
        active.permission = Set(permission);
    }
    active.updated_at = Set(Utc::now().fixed_offset());
    let updated = active.update(state.db()).await?;
    audit::record(
        state,
        space_id,
        user_id,
        "group.update",
        "space_group",
        Some(group_id),
        serde_json::json!({ "name": updated.name, "permission": updated.permission }),
    )
    .await;
    group_dto(state, &updated).await
}

/// 删除权限组。
pub async fn delete(state: &AppState, user_id: i64, space_id: i64, group_id: i64) -> AppResult<()> {
    permissions::require_role(state.db(), space_id, user_id, SpaceRole::Admin).await?;
    find_group(state, space_id, group_id).await?;
    space_group::Entity::delete_by_id(group_id)
        .exec(state.db())
        .await?;
    audit::record(
        state,
        space_id,
        user_id,
        "group.delete",
        "space_group",
        Some(group_id),
        serde_json::Value::Null,
    )
    .await;
    Ok(())
}

/// 添加组成员；目标必须已经是空间成员。
pub async fn add_member(
    state: &AppState,
    user_id: i64,
    space_id: i64,
    group_id: i64,
    input: AddGroupMemberInput,
) -> AppResult<SpaceGroupDto> {
    permissions::require_role(state.db(), space_id, user_id, SpaceRole::Admin).await?;
    let group = find_group(state, space_id, group_id).await?;
    let target_id = ids::parse_id(&input.user_id, "user_id")?;
    permissions::require_member(state.db(), space_id, target_id).await?;
    if space_group_member::Entity::find_by_id((group_id, target_id))
        .one(state.db())
        .await?
        .is_some()
    {
        return Err(AppError::Conflict("该用户已在权限组中".to_owned()));
    }
    space_group_member::ActiveModel {
        group_id: Set(group_id),
        user_id: Set(target_id),
        joined_at: Set(Utc::now().fixed_offset()),
    }
    .insert(state.db())
    .await?;
    audit::record(
        state,
        space_id,
        user_id,
        "group.member.add",
        "space_group",
        Some(group_id),
        serde_json::json!({ "user_id": target_id }),
    )
    .await;
    group_dto(state, &group).await
}

/// 移除组成员。
pub async fn remove_member(
    state: &AppState,
    user_id: i64,
    space_id: i64,
    group_id: i64,
    target_id: i64,
) -> AppResult<SpaceGroupDto> {
    permissions::require_role(state.db(), space_id, user_id, SpaceRole::Admin).await?;
    let group = find_group(state, space_id, group_id).await?;
    space_group_member::Entity::delete_by_id((group_id, target_id))
        .exec(state.db())
        .await?;
    audit::record(
        state,
        space_id,
        user_id,
        "group.member.remove",
        "space_group",
        Some(group_id),
        serde_json::json!({ "user_id": target_id }),
    )
    .await;
    group_dto(state, &group).await
}

async fn find_group(
    state: &AppState,
    space_id: i64,
    group_id: i64,
) -> AppResult<space_group::Model> {
    space_group::Entity::find_by_id(group_id)
        .filter(space_group::Column::SpaceId.eq(space_id))
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("权限组不存在".to_owned()))
}

async fn group_dto(state: &AppState, group: &space_group::Model) -> AppResult<SpaceGroupDto> {
    let rows = space_group_member::Entity::find()
        .filter(space_group_member::Column::GroupId.eq(group.id))
        .find_also_related(user::Entity)
        .order_by_asc(space_group_member::Column::JoinedAt)
        .all(state.db())
        .await?;
    let members = rows
        .into_iter()
        .filter_map(|(member, user)| {
            user.map(|user| SpaceGroupMemberDto {
                user: UserBrief::from(&user),
                joined_at: crate::dto::format_time(&member.joined_at),
            })
        })
        .collect();
    Ok(SpaceGroupDto {
        id: group.id.to_string(),
        space_id: group.space_id.to_string(),
        name: group.name.clone(),
        permission: group.permission.clone(),
        members,
        created_at: crate::dto::format_time(&group.created_at),
        updated_at: crate::dto::format_time(&group.updated_at),
    })
}

/// 某用户在空间内通过权限组获得的最高角色。
pub async fn group_role(
    state: &AppState,
    space_id: i64,
    user_id: i64,
) -> AppResult<Option<SpaceRole>> {
    let membership = space_group_member::Entity::find()
        .filter(space_group_member::Column::UserId.eq(user_id))
        .all(state.db())
        .await?;
    if membership.is_empty() {
        return Ok(None);
    }
    let group_ids: Vec<i64> = membership.into_iter().map(|m| m.group_id).collect();
    let groups = space_group::Entity::find()
        .filter(space_group::Column::SpaceId.eq(space_id))
        .filter(space_group::Column::Id.is_in(group_ids))
        .all(state.db())
        .await?;
    Ok(groups
        .iter()
        .filter_map(|group| permission_to_role(&group.permission))
        .max())
}

/// 有效角色（包含权限组）。
pub async fn effective_role(
    state: &AppState,
    space_id: i64,
    user_id: i64,
) -> AppResult<Option<SpaceRole>> {
    let direct = permissions::role_of(state.db(), space_id, user_id).await?;
    let group = group_role(state, space_id, user_id).await?;
    Ok(direct.max(group))
}

/// 组成员用户 ID 集合（用于前端过滤可选成员）。
pub async fn group_member_ids(state: &AppState, group_id: i64) -> AppResult<HashSet<i64>> {
    Ok(space_group_member::Entity::find()
        .filter(space_group_member::Column::GroupId.eq(group_id))
        .all(state.db())
        .await?
        .into_iter()
        .map(|member| member.user_id)
        .collect())
}
