//! 历史版本：列表、详情、diff 与回滚。

use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, Set,
    TransactionTrait,
};

use crate::dto::{
    DiffResult, DocumentContentDto, PageQuery, PageResult, SpaceRole, VersionMetaDto,
};
use crate::entities::{document, document_version, user};
use crate::error::{AppError, AppResult};
use crate::service::{audit, documents, permissions};
use crate::state::AppState;

/// 分页列出版本元数据（不返回正文）。
pub async fn list_versions(
    state: &AppState,
    user_id: i64,
    doc_id: i64,
    query: &PageQuery,
) -> AppResult<PageResult<VersionMetaDto>> {
    let (document, _) = permissions::document_for_member(state.db(), doc_id, user_id).await?;
    let paginator = document_version::Entity::find()
        .filter(document_version::Column::DocId.eq(document.id))
        .order_by_desc(document_version::Column::Version)
        .paginate(state.db(), u64::from(query.page_size()));
    let total = paginator.num_items().await? as i64;
    let rows = paginator
        .fetch_page(u64::from(query.page().saturating_sub(1)))
        .await?;

    let mut items = Vec::with_capacity(rows.len());
    for version in rows {
        let saved_by = user_by_id(state, version.saved_by).await?;
        items.push(VersionMetaDto::from_models(&version, &saved_by));
    }
    Ok(PageResult::new(total, query, items))
}

/// 查看某个版本的全量内容。
pub async fn get_version(
    state: &AppState,
    user_id: i64,
    doc_id: i64,
    version: i64,
) -> AppResult<DocumentContentDto> {
    let (document, _) = permissions::document_for_member(state.db(), doc_id, user_id).await?;
    let snapshot = find_version(state, document.id, version).await?;
    let saved_by = user_by_id(state, snapshot.saved_by).await?;
    Ok(DocumentContentDto::from_version(
        document.id,
        &snapshot,
        &saved_by,
    ))
}

/// 生成 unified diff。
pub async fn diff(
    state: &AppState,
    user_id: i64,
    doc_id: i64,
    base: i64,
    target: i64,
) -> AppResult<DiffResult> {
    let (document, _) = permissions::document_for_member(state.db(), doc_id, user_id).await?;
    let base_snapshot = find_version(state, document.id, base).await?;
    let target_snapshot = find_version(state, document.id, target).await?;

    let diff = similar::TextDiff::from_lines(&base_snapshot.content, &target_snapshot.content)
        .unified_diff()
        .context_radius(3)
        .header(&format!("v{base}"), &format!("v{target}"))
        .to_string();

    Ok(DiffResult {
        base,
        target,
        format: "unified",
        diff,
    })
}

/// 回滚到指定版本：生成新版本，不覆盖历史。
pub async fn rollback(
    state: &AppState,
    user_id: i64,
    doc_id: i64,
    version: i64,
) -> AppResult<DocumentContentDto> {
    let (document, _) = permissions::document_for_member(state.db(), doc_id, user_id).await?;
    permissions::require_role(state.db(), document.space_id, user_id, SpaceRole::Editor).await?;
    let snapshot = find_version(state, document.id, version).await?;

    // 回滚会恢复旧标题，需要确保不与空间内其他活跃文档重名。
    documents::ensure_title_available(state, document.space_id, &snapshot.title, Some(document.id))
        .await?;

    let now = Utc::now().fixed_offset();
    let new_revision = document.revision + 1;
    let txn = state.db().begin().await?;
    let mut active: document::ActiveModel = document.into();
    active.title = Set(snapshot.title.clone());
    active.content = Set(snapshot.content.clone());
    active.revision = Set(new_revision);
    active.updated_by = Set(user_id);
    active.updated_at = Set(now);
    let updated = active.update(&txn).await?;
    documents::insert_version(
        &txn,
        &updated,
        user_id,
        Some(format!("回滚到 v{version}")),
        now,
    )
    .await?;
    txn.commit().await?;
    audit::record(
        state,
        updated.space_id,
        user_id,
        "version.rollback",
        "document",
        Some(updated.id),
        serde_json::json!({ "target_version": version, "new_revision": new_revision }),
    )
    .await;

    let updated_by = user_by_id(state, user_id).await?;
    Ok(DocumentContentDto::from_model(&updated, &updated_by))
}

async fn find_version(
    state: &AppState,
    doc_id: i64,
    version: i64,
) -> AppResult<document_version::Model> {
    document_version::Entity::find()
        .filter(document_version::Column::DocId.eq(doc_id))
        .filter(document_version::Column::Version.eq(version))
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("版本不存在".to_owned()))
}

async fn user_by_id(state: &AppState, id: i64) -> AppResult<user::Model> {
    user::Entity::find_by_id(id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("版本引用的用户 {id} 不存在")))
}
