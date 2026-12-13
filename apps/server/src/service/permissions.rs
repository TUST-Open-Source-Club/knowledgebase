//! 空间权限判定。
//!
//! 约定（见 `docs/prd.md` §2 与 `docs/architecture.md`「权限判定」）：
//! - 非空间成员访问空间内资源返回 `404 NOT_FOUND`，不暴露资源存在性；
//! - 已是成员但角色不足返回 `403 FORBIDDEN`；
//! - 权限判定只在服务端执行。

use std::collections::HashMap;

use sea_orm::{ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, QueryFilter};

use crate::dto::SpaceRole;
use crate::entities::{document, space, space_group_grant, space_member, user, user_group_member};
use crate::error::{AppError, AppResult};
use crate::service::groups;

/// 合并直接成员和全局用户组授权可访问的空间及最高角色。
pub async fn accessible_space_roles(
    db: &DatabaseConnection,
    user_id: i64,
) -> AppResult<HashMap<i64, SpaceRole>> {
    let mut roles = HashMap::new();
    let memberships = space_member::Entity::find()
        .filter(space_member::Column::UserId.eq(user_id))
        .all(db)
        .await?;
    for member in memberships {
        if let Some(role) = SpaceRole::parse(&member.role) {
            roles
                .entry(member.space_id)
                .and_modify(|current: &mut SpaceRole| *current = (*current).max(role))
                .or_insert(role);
        }
    }

    let memberships = user_group_member::Entity::find()
        .filter(user_group_member::Column::UserId.eq(user_id))
        .all(db)
        .await?;
    let group_ids: Vec<i64> = memberships.into_iter().map(|item| item.group_id).collect();
    if !group_ids.is_empty() {
        let grants = space_group_grant::Entity::find()
            .filter(space_group_grant::Column::GroupId.is_in(group_ids))
            .all(db)
            .await?;
        for grant in grants {
            if let Some(role) = groups::permission_to_role(&grant.permission) {
                roles
                    .entry(grant.space_id)
                    .and_modify(|current| *current = (*current).max(role))
                    .or_insert(role);
            }
        }
    }
    Ok(roles)
}

/// 合并直接成员和全局用户组授权可访问的空间。
pub async fn accessible_space_ids(db: &DatabaseConnection, user_id: i64) -> AppResult<Vec<i64>> {
    let mut ids: Vec<i64> = accessible_space_roles(db, user_id)
        .await?
        .into_keys()
        .collect();
    ids.sort_unstable();
    Ok(ids)
}

/// 读取用户在指定空间的角色；不是成员时返回 `None`。
pub async fn role_of(
    db: &DatabaseConnection,
    space_id: i64,
    user_id: i64,
) -> AppResult<Option<SpaceRole>> {
    let member = space_member::Entity::find()
        .filter(space_member::Column::SpaceId.eq(space_id))
        .filter(space_member::Column::UserId.eq(user_id))
        .one(db)
        .await?;
    let direct = member.and_then(|member| SpaceRole::parse(&member.role));
    let memberships = user_group_member::Entity::find()
        .filter(user_group_member::Column::UserId.eq(user_id))
        .all(db)
        .await?;
    let group_ids: Vec<i64> = memberships.into_iter().map(|item| item.group_id).collect();
    let group_role = if group_ids.is_empty() {
        None
    } else {
        space_group_grant::Entity::find()
            .filter(space_group_grant::Column::SpaceId.eq(space_id))
            .filter(space_group_grant::Column::GroupId.is_in(group_ids))
            .all(db)
            .await?
            .iter()
            .filter_map(|grant| groups::permission_to_role(&grant.permission))
            .max()
    };
    Ok(direct.max(group_role))
}

/// 要求请求者是空间成员，否则返回 404。
pub async fn require_member(
    db: &DatabaseConnection,
    space_id: i64,
    user_id: i64,
) -> AppResult<space_member::Model> {
    if let Some(member) = space_member::Entity::find()
        .filter(space_member::Column::SpaceId.eq(space_id))
        .filter(space_member::Column::UserId.eq(user_id))
        .one(db)
        .await?
    {
        return Ok(member);
    }
    // 全局用户组授权也可以让非直接成员访问空间；构造一个只读视图模型。
    let role = role_of(db, space_id, user_id)
        .await?
        .ok_or_else(|| AppError::NotFound("空间不存在".to_owned()))?;
    Ok(space_member::Model {
        space_id,
        user_id,
        role: role.as_str().to_owned(),
        joined_at: chrono::Utc::now().fixed_offset(),
    })
}

/// 确保用户存在。
pub async fn require_user(db: &DatabaseConnection, user_id: i64) -> AppResult<user::Model> {
    user::Entity::find_by_id(user_id)
        .one(db)
        .await?
        .ok_or_else(|| AppError::NotFound("用户不存在".to_owned()))
}

/// 要求请求者至少具备 `minimum` 角色。
pub async fn require_role(
    db: &DatabaseConnection,
    space_id: i64,
    user_id: i64,
    minimum: SpaceRole,
) -> AppResult<space_member::Model> {
    let role = role_of(db, space_id, user_id)
        .await?
        .ok_or_else(|| AppError::NotFound("空间不存在".to_owned()))?;
    if role < minimum {
        return Err(AppError::Forbidden(
            "当前角色没有执行该操作的权限".to_owned(),
        ));
    }
    let member = require_member(db, space_id, user_id).await?;
    Ok(member)
}

/// 读取未删除的文档，并校验当前用户是文档所在空间的成员。
pub async fn document_for_member(
    db: &DatabaseConnection,
    doc_id: i64,
    user_id: i64,
) -> AppResult<(document::Model, space_member::Model)> {
    let document = find_active_document(db, doc_id).await?;
    let member = require_member(db, document.space_id, user_id).await?;
    Ok((document, member))
}

/// 读取回收站中的文档，并校验成员身份。
pub async fn deleted_document_for_member(
    db: &DatabaseConnection,
    doc_id: i64,
    user_id: i64,
) -> AppResult<(document::Model, space_member::Model)> {
    let document = document::Entity::find_by_id(doc_id)
        .one(db)
        .await?
        .filter(|document| document.deleted_at.is_some())
        .ok_or_else(|| AppError::NotFound("文档不存在".to_owned()))?;
    let member = require_member(db, document.space_id, user_id).await?;
    Ok((document, member))
}

/// 读取未删除的文档；不存在或已删除都返回 404。
pub async fn find_active_document<C: ConnectionTrait>(
    db: &C,
    doc_id: i64,
) -> AppResult<document::Model> {
    document::Entity::find_by_id(doc_id)
        .one(db)
        .await?
        .filter(|document| document.deleted_at.is_none())
        .ok_or_else(|| AppError::NotFound("文档不存在".to_owned()))
}

/// 读取空间；不存在返回 404。
pub async fn find_space<C: ConnectionTrait>(db: &C, space_id: i64) -> AppResult<space::Model> {
    space::Entity::find_by_id(space_id)
        .one(db)
        .await?
        .ok_or_else(|| AppError::NotFound("空间不存在".to_owned()))
}
