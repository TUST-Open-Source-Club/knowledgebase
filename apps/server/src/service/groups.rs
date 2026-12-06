//! 全局用户组与空间上的 POSIX 式组授权。
//!
//! 权限映射：READ -> VIEWER，WRITE -> EDITOR，MANAGE -> ADMIN。
//! 用户最终空间角色 = max(直接成员角色, 其所属全局用户组在该空间获得的最高权限)。

use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, Set,
};

use crate::dto::{
    AddUserGroupMemberInput, CreateUserGroupInput, GrantSpaceGroupInput, SpaceGroupGrantDto,
    SpaceRole, UpdateUserGroupInput, UserBrief, UserGroupDetailDto, UserGroupDto,
    UserGroupMemberDto,
};
use crate::entities::{space_group_grant, user, user_group, user_group_member};
use crate::error::{AppError, AppResult};
use crate::ids;
use crate::service::{audit, permissions, site};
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
            "用户组名称需为 2～64 个字符",
        ));
    }
    Ok(name.to_owned())
}

fn normalize_description(description: Option<String>) -> AppResult<String> {
    let description = description.unwrap_or_default().trim().to_owned();
    if description.chars().count() > 255 {
        return Err(crate::validation::invalid(
            "description",
            "描述不能超过 255 个字符",
        ));
    }
    Ok(description)
}

/// 列出全局用户组（登录用户可读取，用于空间授权选择）。
pub async fn list_groups(state: &AppState, user_id: i64) -> AppResult<Vec<UserGroupDto>> {
    permissions::require_user(state.db(), user_id).await?;
    let groups = user_group::Entity::find()
        .order_by_asc(user_group::Column::Name)
        .all(state.db())
        .await?;
    let mut result = Vec::with_capacity(groups.len());
    for group in groups {
        result.push(group_dto(state, &group).await?);
    }
    Ok(result)
}

/// 用户组详情（站点管理员）。
pub async fn group_detail(
    state: &AppState,
    user_id: i64,
    group_id: i64,
) -> AppResult<UserGroupDetailDto> {
    site::ensure_site_admin(state, user_id).await?;
    let group = find_group(state, group_id).await?;
    let rows = user_group_member::Entity::find()
        .filter(user_group_member::Column::GroupId.eq(group_id))
        .find_also_related(user::Entity)
        .order_by_asc(user_group_member::Column::JoinedAt)
        .all(state.db())
        .await?;
    let members = rows
        .into_iter()
        .filter_map(|(member, user)| {
            user.map(|user| UserGroupMemberDto {
                group_id: group_id.to_string(),
                user: UserBrief::from(&user),
                joined_at: crate::dto::format_time(&member.joined_at),
            })
        })
        .collect();
    Ok(UserGroupDetailDto {
        group: group_dto(state, &group).await?,
        members,
    })
}

/// 创建全局用户组（站点管理员）。
pub async fn create_group(
    state: &AppState,
    user_id: i64,
    input: CreateUserGroupInput,
) -> AppResult<UserGroupDto> {
    site::ensure_site_admin(state, user_id).await?;
    let name = normalize_name(&input.name)?;
    if user_group::Entity::find()
        .filter(user_group::Column::Name.eq(&name))
        .one(state.db())
        .await?
        .is_some()
    {
        return Err(AppError::Conflict("同名用户组已存在".to_owned()));
    }
    let now = Utc::now().fixed_offset();
    let model = user_group::ActiveModel {
        id: Set(ids::next_id()),
        name: Set(name),
        description: Set(normalize_description(input.description)?),
        created_by: Set(user_id),
        created_at: Set(now),
        updated_at: Set(now),
    }
    .insert(state.db())
    .await?;
    group_dto(state, &model).await
}

/// 修改全局用户组。
pub async fn update_group(
    state: &AppState,
    user_id: i64,
    group_id: i64,
    input: UpdateUserGroupInput,
) -> AppResult<UserGroupDto> {
    site::ensure_site_admin(state, user_id).await?;
    let group = find_group(state, group_id).await?;
    let name = match input.name {
        Some(value) => Some(normalize_name(&value)?),
        None => None,
    };
    if let Some(name) = name.as_deref()
        && user_group::Entity::find()
            .filter(user_group::Column::Name.eq(name))
            .filter(user_group::Column::Id.ne(group_id))
            .one(state.db())
            .await?
            .is_some()
    {
        return Err(AppError::Conflict("同名用户组已存在".to_owned()));
    }
    let mut active: user_group::ActiveModel = group.into();
    if let Some(name) = name {
        active.name = Set(name);
    }
    if input.description.is_some() {
        active.description = Set(normalize_description(input.description)?);
    }
    active.updated_at = Set(Utc::now().fixed_offset());
    let updated = active.update(state.db()).await?;
    group_dto(state, &updated).await
}

/// 删除全局用户组；空间授权级联删除。
pub async fn delete_group(state: &AppState, user_id: i64, group_id: i64) -> AppResult<()> {
    site::ensure_site_admin(state, user_id).await?;
    find_group(state, group_id).await?;
    user_group::Entity::delete_by_id(group_id)
        .exec(state.db())
        .await?;
    Ok(())
}

/// 添加全局用户组成员。
pub async fn add_group_member(
    state: &AppState,
    user_id: i64,
    group_id: i64,
    input: AddUserGroupMemberInput,
) -> AppResult<UserGroupDetailDto> {
    site::ensure_site_admin(state, user_id).await?;
    find_group(state, group_id).await?;
    let target_id = ids::parse_id(&input.user_id, "user_id")?;
    permissions::require_user(state.db(), target_id).await?;
    if user_group_member::Entity::find_by_id((group_id, target_id))
        .one(state.db())
        .await?
        .is_some()
    {
        return Err(AppError::Conflict("该用户已在用户组中".to_owned()));
    }
    user_group_member::ActiveModel {
        group_id: Set(group_id),
        user_id: Set(target_id),
        joined_at: Set(Utc::now().fixed_offset()),
    }
    .insert(state.db())
    .await?;
    group_detail(state, user_id, group_id).await
}

/// 移除全局用户组成员。
pub async fn remove_group_member(
    state: &AppState,
    user_id: i64,
    group_id: i64,
    target_id: i64,
) -> AppResult<UserGroupDetailDto> {
    site::ensure_site_admin(state, user_id).await?;
    find_group(state, group_id).await?;
    user_group_member::Entity::delete_by_id((group_id, target_id))
        .exec(state.db())
        .await?;
    group_detail(state, user_id, group_id).await
}

/// 列出空间上的用户组授权。
pub async fn list_space_grants(
    state: &AppState,
    user_id: i64,
    space_id: i64,
) -> AppResult<Vec<SpaceGroupGrantDto>> {
    permissions::require_role(state.db(), space_id, user_id, SpaceRole::Admin).await?;
    let grants = space_group_grant::Entity::find()
        .filter(space_group_grant::Column::SpaceId.eq(space_id))
        .order_by_asc(space_group_grant::Column::CreatedAt)
        .all(state.db())
        .await?;
    let mut result = Vec::with_capacity(grants.len());
    for grant in grants {
        let group = find_group(state, grant.group_id).await?;
        result.push(SpaceGroupGrantDto {
            space_id: space_id.to_string(),
            group: group_dto(state, &group).await?,
            permission: grant.permission,
            created_at: crate::dto::format_time(&grant.created_at),
        });
    }
    Ok(result)
}

/// 给空间授予全局用户组权限。
pub async fn grant_space_group(
    state: &AppState,
    user_id: i64,
    space_id: i64,
    input: GrantSpaceGroupInput,
) -> AppResult<SpaceGroupGrantDto> {
    permissions::require_role(state.db(), space_id, user_id, SpaceRole::Admin).await?;
    let group_id = ids::parse_id(&input.group_id, "group_id")?;
    let group = find_group(state, group_id).await?;
    let permission = normalize_permission(&input.permission)?;
    let existing = space_group_grant::Entity::find_by_id((space_id, group_id))
        .one(state.db())
        .await?;
    if existing.is_some() {
        space_group_grant::ActiveModel {
            space_id: Set(space_id),
            group_id: Set(group_id),
            permission: Set(permission.clone()),
            created_by: Set(user_id),
            created_at: Set(Utc::now().fixed_offset()),
        }
        .update(state.db())
        .await?;
    } else {
        space_group_grant::ActiveModel {
            space_id: Set(space_id),
            group_id: Set(group_id),
            permission: Set(permission.clone()),
            created_by: Set(user_id),
            created_at: Set(Utc::now().fixed_offset()),
        }
        .insert(state.db())
        .await?;
    }
    audit::record(
        state,
        space_id,
        user_id,
        "group.grant",
        "space",
        Some(space_id),
        serde_json::json!({ "group_id": group_id, "permission": permission }),
    )
    .await;
    let grant = space_group_grant::Entity::find_by_id((space_id, group_id))
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("组授权写入失败")))?;
    Ok(SpaceGroupGrantDto {
        space_id: space_id.to_string(),
        group: group_dto(state, &group).await?,
        permission: grant.permission,
        created_at: crate::dto::format_time(&grant.created_at),
    })
}

/// 撤销空间上的用户组授权。
pub async fn revoke_space_group(
    state: &AppState,
    user_id: i64,
    space_id: i64,
    group_id: i64,
) -> AppResult<()> {
    permissions::require_role(state.db(), space_id, user_id, SpaceRole::Admin).await?;
    space_group_grant::Entity::delete_by_id((space_id, group_id))
        .exec(state.db())
        .await?;
    Ok(())
}

/// 用户通过全局用户组在空间获得的最高角色。
pub async fn group_role(
    state: &AppState,
    space_id: i64,
    user_id: i64,
) -> AppResult<Option<SpaceRole>> {
    let memberships = user_group_member::Entity::find()
        .filter(user_group_member::Column::UserId.eq(user_id))
        .all(state.db())
        .await?;
    if memberships.is_empty() {
        return Ok(None);
    }
    let group_ids: Vec<i64> = memberships.into_iter().map(|item| item.group_id).collect();
    let grants = space_group_grant::Entity::find()
        .filter(space_group_grant::Column::SpaceId.eq(space_id))
        .filter(space_group_grant::Column::GroupId.is_in(group_ids))
        .all(state.db())
        .await?;
    Ok(grants
        .iter()
        .filter_map(|grant| permission_to_role(&grant.permission))
        .max())
}

async fn find_group(state: &AppState, group_id: i64) -> AppResult<user_group::Model> {
    user_group::Entity::find_by_id(group_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("用户组不存在".to_owned()))
}

async fn group_dto(state: &AppState, group: &user_group::Model) -> AppResult<UserGroupDto> {
    let member_count = user_group_member::Entity::find()
        .filter(user_group_member::Column::GroupId.eq(group.id))
        .count(state.db())
        .await? as i64;
    Ok(UserGroupDto {
        id: group.id.to_string(),
        name: group.name.clone(),
        description: group.description.clone(),
        member_count,
        created_at: crate::dto::format_time(&group.created_at),
    })
}
