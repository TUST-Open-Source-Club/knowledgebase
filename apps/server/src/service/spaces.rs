//! 空间与成员管理。

use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, Set,
    TransactionTrait,
};

use crate::dto::{
    AddMemberInput, PageQuery, PageResult, SpaceDto, SpaceMemberDto, SpacePatchInput, SpaceRole,
    UpdateMemberInput,
};
use crate::entities::{document, space, space_group_grant, space_member, user, user_group_member};
use crate::error::{AppError, AppResult};
use crate::ids;
use crate::service::{audit, permissions};
use crate::state::AppState;
use crate::validation;

/// 列出当前用户加入的空间。
pub async fn list_spaces(
    state: &AppState,
    user_id: i64,
    query: &PageQuery,
) -> AppResult<PageResult<SpaceDto>> {
    let memberships = space_member::Entity::find()
        .filter(space_member::Column::UserId.eq(user_id))
        .all(state.db())
        .await?;
    let mut ids: Vec<i64> = memberships.iter().map(|member| member.space_id).collect();

    let groups = user_group_member::Entity::find()
        .filter(user_group_member::Column::UserId.eq(user_id))
        .all(state.db())
        .await?;
    let group_ids: Vec<i64> = groups.into_iter().map(|group| group.group_id).collect();
    if !group_ids.is_empty() {
        let grants = space_group_grant::Entity::find()
            .filter(space_group_grant::Column::GroupId.is_in(group_ids))
            .all(state.db())
            .await?;
        ids.extend(grants.into_iter().map(|grant| grant.space_id));
    }
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Ok(PageResult::new(0, query, Vec::new()));
    }

    let spaces = space::Entity::find()
        .filter(space::Column::Id.is_in(ids))
        .order_by_desc(space::Column::UpdatedAt)
        .all(state.db())
        .await?;
    let total = spaces.len() as i64;
    let offset = (query.page().saturating_sub(1) * query.page_size()) as usize;
    let mut items = Vec::new();
    for space in spaces
        .into_iter()
        .skip(offset)
        .take(query.page_size() as usize)
    {
        let role = permissions::role_of(state.db(), space.id, user_id)
            .await?
            .unwrap_or(SpaceRole::Viewer);
        let doc_count = active_doc_count(state, space.id).await?;
        items.push(SpaceDto::from_model(
            &space,
            role.as_str().to_owned(),
            doc_count,
        ));
    }
    Ok(PageResult::new(total, query, items))
}

/// 创建空间，并自动写入 OWNER 成员记录。
pub async fn create_space(
    state: &AppState,
    user_id: i64,
    input: crate::dto::SpaceInput,
) -> AppResult<SpaceDto> {
    let name = validation::space_name(&input.name)?;
    let description = match input.description {
        Some(description) => validation::space_description(&description)?,
        None => String::new(),
    };
    let now = Utc::now().fixed_offset();
    let txn = state.db().begin().await?;

    let model = space::ActiveModel {
        id: Set(ids::next_id()),
        name: Set(name),
        description: Set(description),
        owner_id: Set(user_id),
        is_public: Set(false),
        public_slug: Set(None),
        created_at: Set(now),
        updated_at: Set(now),
    }
    .insert(&txn)
    .await?;

    space_member::ActiveModel {
        space_id: Set(model.id),
        user_id: Set(user_id),
        role: Set(SpaceRole::Owner.as_str().to_owned()),
        joined_at: Set(now),
    }
    .insert(&txn)
    .await?;

    txn.commit().await?;
    Ok(SpaceDto::from_model(
        &model,
        SpaceRole::Owner.as_str().to_owned(),
        0,
    ))
}

/// 查看空间详情（仅成员）。
pub async fn get_space(state: &AppState, user_id: i64, space_id: i64) -> AppResult<SpaceDto> {
    permissions::require_member(state.db(), space_id, user_id).await?;
    let role = permissions::role_of(state.db(), space_id, user_id)
        .await?
        .ok_or_else(|| AppError::NotFound("空间不存在".to_owned()))?;
    let model = permissions::find_space(state.db(), space_id).await?;
    let doc_count = active_doc_count(state, space_id).await?;
    Ok(SpaceDto::from_model(
        &model,
        role.as_str().to_owned(),
        doc_count,
    ))
}

/// 修改空间名称 / 描述（仅 OWNER，按 PRD 权限矩阵）。
pub async fn update_space(
    state: &AppState,
    user_id: i64,
    space_id: i64,
    input: SpacePatchInput,
) -> AppResult<SpaceDto> {
    permissions::require_role(state.db(), space_id, user_id, SpaceRole::Owner).await?;
    let model = permissions::find_space(state.db(), space_id).await?;

    let name = match input.name {
        Some(name) => Some(validation::space_name(&name)?),
        None => None,
    };
    let description = match input.description {
        Some(description) => Some(validation::space_description(&description)?),
        None => None,
    };

    let mut active: space::ActiveModel = model.into();
    if let Some(name) = name {
        active.name = Set(name);
    }
    if let Some(description) = description {
        active.description = Set(description);
    }
    active.updated_at = Set(Utc::now().fixed_offset());
    let updated = active.update(state.db()).await?;
    audit::record(
        state,
        space_id,
        user_id,
        "space.update",
        "space",
        Some(space_id),
        serde_json::json!({ "name": updated.name }),
    )
    .await;
    let role = permissions::role_of(state.db(), space_id, user_id)
        .await?
        .ok_or_else(|| AppError::NotFound("空间不存在".to_owned()))?;
    let doc_count = active_doc_count(state, space_id).await?;
    Ok(SpaceDto::from_model(
        &updated,
        role.as_str().to_owned(),
        doc_count,
    ))
}

/// 删除空间；空间内成员、文档、版本由外键级联删除。
pub async fn delete_space(state: &AppState, user_id: i64, space_id: i64) -> AppResult<()> {
    permissions::require_role(state.db(), space_id, user_id, SpaceRole::Owner).await?;
    let result = space::Entity::delete_by_id(space_id)
        .exec(state.db())
        .await?;
    if result.rows_affected == 0 {
        return Err(AppError::NotFound("空间不存在".to_owned()));
    }
    Ok(())
}

/// 分页列出空间成员。
pub async fn list_members(
    state: &AppState,
    user_id: i64,
    space_id: i64,
    query: &PageQuery,
) -> AppResult<PageResult<SpaceMemberDto>> {
    permissions::require_member(state.db(), space_id, user_id).await?;
    let paginator = space_member::Entity::find()
        .filter(space_member::Column::SpaceId.eq(space_id))
        .find_also_related(user::Entity)
        .order_by_asc(space_member::Column::JoinedAt)
        .paginate(state.db(), u64::from(query.page_size()));
    let total = paginator.num_items().await? as i64;
    let rows = paginator
        .fetch_page(u64::from(query.page().saturating_sub(1)))
        .await?;

    let items = rows
        .into_iter()
        .filter_map(|(member, user)| user.map(|user| SpaceMemberDto::from_models(&member, &user)))
        .collect();
    Ok(PageResult::new(total, query, items))
}

/// 邀请成员。
pub async fn add_member(
    state: &AppState,
    user_id: i64,
    space_id: i64,
    input: AddMemberInput,
) -> AppResult<SpaceMemberDto> {
    permissions::require_role(state.db(), space_id, user_id, SpaceRole::Admin).await?;
    let target_id = ids::parse_id(&input.user_id, "user_id")?;
    let role = validation::member_role(&input.role)?;
    let target = user::Entity::find_by_id(target_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("用户不存在".to_owned()))?;

    if space_member::Entity::find()
        .filter(space_member::Column::SpaceId.eq(space_id))
        .filter(space_member::Column::UserId.eq(target_id))
        .one(state.db())
        .await?
        .is_some()
    {
        return Err(AppError::Conflict("该用户已经是空间成员".to_owned()));
    }

    let member = space_member::ActiveModel {
        space_id: Set(space_id),
        user_id: Set(target_id),
        role: Set(role.as_str().to_owned()),
        joined_at: Set(Utc::now().fixed_offset()),
    }
    .insert(state.db())
    .await?;
    audit::record(
        state,
        space_id,
        user_id,
        "member.add",
        "user",
        Some(target_id),
        serde_json::json!({ "role": role.as_str() }),
    )
    .await;

    Ok(SpaceMemberDto::from_models(&member, &target))
}

/// 修改成员角色；OWNER 不可被修改。
pub async fn update_member(
    state: &AppState,
    user_id: i64,
    space_id: i64,
    target_id: i64,
    input: UpdateMemberInput,
) -> AppResult<SpaceMemberDto> {
    permissions::require_role(state.db(), space_id, user_id, SpaceRole::Admin).await?;
    let role = validation::member_role(&input.role)?;
    let member = find_member(state, space_id, target_id).await?;
    if member.role == SpaceRole::Owner.as_str() {
        return Err(AppError::Conflict("不能修改 OWNER 的角色".to_owned()));
    }
    let target = user::Entity::find_by_id(target_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("用户不存在".to_owned()))?;

    let mut active: space_member::ActiveModel = member.into();
    active.role = Set(role.as_str().to_owned());
    let updated = active.update(state.db()).await?;
    audit::record(
        state,
        space_id,
        user_id,
        "member.update",
        "user",
        Some(target_id),
        serde_json::json!({ "role": role.as_str() }),
    )
    .await;
    Ok(SpaceMemberDto::from_models(&updated, &target))
}

/// 移除成员；OWNER 不可被移除。
pub async fn remove_member(
    state: &AppState,
    user_id: i64,
    space_id: i64,
    target_id: i64,
) -> AppResult<()> {
    permissions::require_role(state.db(), space_id, user_id, SpaceRole::Admin).await?;
    let member = find_member(state, space_id, target_id).await?;
    if member.role == SpaceRole::Owner.as_str() {
        return Err(AppError::Conflict("不能移除 OWNER".to_owned()));
    }
    space_member::Entity::delete_many()
        .filter(space_member::Column::SpaceId.eq(space_id))
        .filter(space_member::Column::UserId.eq(target_id))
        .exec(state.db())
        .await?;
    audit::record(
        state,
        space_id,
        user_id,
        "member.remove",
        "user",
        Some(target_id),
        serde_json::Value::Null,
    )
    .await;
    Ok(())
}

async fn find_member(
    state: &AppState,
    space_id: i64,
    target_id: i64,
) -> AppResult<space_member::Model> {
    space_member::Entity::find()
        .filter(space_member::Column::SpaceId.eq(space_id))
        .filter(space_member::Column::UserId.eq(target_id))
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("成员不存在".to_owned()))
}

async fn active_doc_count(state: &AppState, space_id: i64) -> AppResult<i64> {
    let count = document::Entity::find()
        .filter(document::Column::SpaceId.eq(space_id))
        .filter(document::Column::DeletedAt.is_null())
        .count(state.db())
        .await?;
    Ok(count as i64)
}
