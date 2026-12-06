//! 文档评论、回复与解决（P1）。

use std::collections::HashMap;

use chrono::Utc;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, QueryOrder, Set};

use crate::dto::{CommentAnchor, CommentDto, CommentInput, CommentQuery, ReplyInput, SpaceRole};
use crate::entities::{comment, user};
use crate::error::{AppError, AppResult};
use crate::ids;
use crate::service::permissions;
use crate::state::AppState;
use crate::validation;

/// 列出文档评论线程。
pub async fn list_comments(
    state: &AppState,
    user_id: i64,
    doc_id: i64,
    query: &CommentQuery,
) -> AppResult<Vec<CommentDto>> {
    let (document, _) = permissions::document_for_member(state.db(), doc_id, user_id).await?;
    let rows = comment::Entity::find()
        .filter(comment::Column::DocId.eq(document.id))
        .order_by_asc(comment::Column::CreatedAt)
        .all(state.db())
        .await?;

    let users = load_users(state, &rows).await?;
    let mut threads: Vec<CommentDto> = rows
        .iter()
        .filter(|row| row.parent_id.is_none())
        .filter(|row| {
            query
                .resolved
                .is_none_or(|resolved| row.resolved == resolved)
        })
        .filter(|row| query.anchor.is_none() || row.anchor_start.is_some())
        .map(|row| build_thread(row, &rows, &users))
        .collect();
    threads.sort_by_key(|thread| thread.created_at.clone());
    Ok(threads)
}

/// 新建顶层评论。
pub async fn create_comment(
    state: &AppState,
    user_id: i64,
    doc_id: i64,
    input: CommentInput,
) -> AppResult<CommentDto> {
    let (document, _) = permissions::document_for_member(state.db(), doc_id, user_id).await?;
    let body = validation::comment_body(&input.body)?;
    let anchor = input
        .anchor
        .ok_or_else(|| validation::invalid("anchor", "顶层评论必须提供文本锚点"))?;
    if !anchor.is_valid() {
        return Err(validation::invalid("anchor", "评论锚点不合法"));
    }
    let len = document.content.chars().count();
    if anchor.end > len {
        return Err(validation::invalid("anchor", "评论锚点超出文档范围"));
    }

    let now = Utc::now().fixed_offset();
    let model = comment::ActiveModel {
        id: Set(ids::next_id()),
        doc_id: Set(document.id),
        parent_id: Set(None),
        anchor_start: Set(Some(anchor.start as i32)),
        anchor_end: Set(Some(anchor.end as i32)),
        body: Set(body),
        author_id: Set(user_id),
        resolved: Set(false),
        created_at: Set(now),
        updated_at: Set(now),
    }
    .insert(state.db())
    .await?;
    let author = user_by_id(state, model.author_id).await?;
    Ok(single_dto(&model, &author))
}

/// 回复顶层评论（v1 只支持一层回复）。
pub async fn create_reply(
    state: &AppState,
    user_id: i64,
    comment_id: i64,
    input: ReplyInput,
) -> AppResult<CommentDto> {
    let parent = find_comment(state, comment_id).await?;
    let (_, _) = permissions::document_for_member(state.db(), parent.doc_id, user_id).await?;
    if parent.parent_id.is_some() {
        return Err(validation::invalid("parent_id", "v1 只支持一级回复"));
    }
    let body = validation::comment_body(&input.body)?;

    let now = Utc::now().fixed_offset();
    let model = comment::ActiveModel {
        id: Set(ids::next_id()),
        doc_id: Set(parent.doc_id),
        parent_id: Set(Some(parent.id)),
        anchor_start: Set(None),
        anchor_end: Set(None),
        body: Set(body),
        author_id: Set(user_id),
        resolved: Set(false),
        created_at: Set(now),
        updated_at: Set(now),
    }
    .insert(state.db())
    .await?;
    let author = user_by_id(state, model.author_id).await?;
    Ok(single_dto(&model, &author))
}

/// 标记评论已解决。
pub async fn resolve_comment(
    state: &AppState,
    user_id: i64,
    comment_id: i64,
) -> AppResult<CommentDto> {
    let model = find_comment(state, comment_id).await?;
    let (_, _) = permissions::document_for_member(state.db(), model.doc_id, user_id).await?;

    let mut active: comment::ActiveModel = model.into();
    active.resolved = Set(true);
    active.updated_at = Set(Utc::now().fixed_offset());
    let updated = active.update(state.db()).await?;
    let author = user_by_id(state, updated.author_id).await?;
    Ok(single_dto(&updated, &author))
}

/// 删除评论：作者本人或空间 ADMIN 及以上。
pub async fn delete_comment(state: &AppState, user_id: i64, comment_id: i64) -> AppResult<()> {
    let model = find_comment(state, comment_id).await?;
    let document = permissions::find_active_document(state.db(), model.doc_id).await?;
    permissions::require_member(state.db(), document.space_id, user_id).await?;
    let role = permissions::role_of(state.db(), document.space_id, user_id)
        .await?
        .ok_or_else(|| AppError::NotFound("空间不存在".to_owned()))?;
    if model.author_id != user_id && role < SpaceRole::Admin {
        return Err(AppError::Forbidden("只能删除自己的评论".to_owned()));
    }

    // 顶层评论连带删除其回复；外键级联在部分 SQLite 配置下不一定开启。
    if model.parent_id.is_none() {
        comment::Entity::delete_many()
            .filter(comment::Column::ParentId.eq(model.id))
            .exec(state.db())
            .await?;
    }
    comment::Entity::delete_by_id(model.id)
        .exec(state.db())
        .await?;
    Ok(())
}

async fn find_comment(state: &AppState, comment_id: i64) -> AppResult<comment::Model> {
    comment::Entity::find_by_id(comment_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("评论不存在".to_owned()))
}

async fn user_by_id(state: &AppState, id: i64) -> AppResult<user::Model> {
    user::Entity::find_by_id(id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("评论作者 {id} 不存在")))
}

async fn load_users(
    state: &AppState,
    rows: &[comment::Model],
) -> AppResult<HashMap<i64, user::Model>> {
    let ids: Vec<i64> = rows.iter().map(|row| row.author_id).collect();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let users = user::Entity::find()
        .filter(user::Column::Id.is_in(ids))
        .all(state.db())
        .await?;
    Ok(users.into_iter().map(|user| (user.id, user)).collect())
}

fn build_thread(
    row: &comment::Model,
    all: &[comment::Model],
    users: &HashMap<i64, user::Model>,
) -> CommentDto {
    let author = users
        .get(&row.author_id)
        .cloned()
        .unwrap_or_else(|| placeholder_user(row.author_id));
    let replies = all
        .iter()
        .filter(|child| child.parent_id == Some(row.id))
        .map(|child| single_dto(child, users.get(&child.author_id).unwrap_or(&author)))
        .collect();
    CommentDto {
        id: row.id.to_string(),
        doc_id: row.doc_id.to_string(),
        anchor: anchor_of(row),
        body: row.body.clone(),
        author: crate::dto::UserBrief::from(&author),
        replies,
        resolved: row.resolved,
        created_at: crate::dto::format_time(&row.created_at),
    }
}

fn single_dto(row: &comment::Model, author: &user::Model) -> CommentDto {
    CommentDto {
        id: row.id.to_string(),
        doc_id: row.doc_id.to_string(),
        anchor: anchor_of(row),
        body: row.body.clone(),
        author: crate::dto::UserBrief::from(author),
        replies: Vec::new(),
        resolved: row.resolved,
        created_at: crate::dto::format_time(&row.created_at),
    }
}

fn anchor_of(row: &comment::Model) -> Option<CommentAnchor> {
    match (row.anchor_start, row.anchor_end) {
        (Some(start), Some(end)) => Some(CommentAnchor {
            kind: "text".to_owned(),
            start: start as usize,
            end: end as usize,
        }),
        _ => None,
    }
}

fn placeholder_user(id: i64) -> user::Model {
    user::Model {
        id,
        email: String::new(),
        password_hash: String::new(),
        name: "已注销用户".to_owned(),
        avatar_url: String::new(),
        totp_secret: None,
        totp_enabled: false,
        is_disabled: false,
        token_version: 0,
        is_site_admin: false,
        created_at: Utc::now().fixed_offset(),
        updated_at: Utc::now().fixed_offset(),
    }
}
