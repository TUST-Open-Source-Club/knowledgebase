//! 文档元数据、正文读写与回收站。

use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, Set, TransactionTrait,
};

use crate::dto::{
    ContentOp, CreateDocumentInput, DocumentContentDto, DocumentListQuery, DocumentMetaDto,
    PageQuery, PageResult, PatchContentInput, PatchDocumentInput, PutContentInput,
    RevisionResponse, SpaceRole,
};
use crate::entities::{document, document_version, user};
use crate::error::{AppError, AppResult, FieldError};
use crate::ids;
use crate::service::{audit, permissions};
use crate::state::AppState;
use crate::validation;

/// 列出空间内未删除的文档（v1 平铺，可按 parent_id / keyword 过滤）。
pub async fn list_documents(
    state: &AppState,
    user_id: i64,
    space_id: i64,
    query: &DocumentListQuery,
) -> AppResult<PageResult<DocumentMetaDto>> {
    permissions::require_member(state.db(), space_id, user_id).await?;
    let page_query = query.page_query();

    let mut selector = document::Entity::find()
        .filter(document::Column::SpaceId.eq(space_id))
        .filter(document::Column::DeletedAt.is_null());

    if let Some(parent) = query.parent_id.as_deref() {
        if parent.is_empty() {
            selector = selector.filter(document::Column::ParentId.is_null());
        } else {
            let parent_id = ids::parse_id(parent, "parent_id")?;
            selector = selector.filter(document::Column::ParentId.eq(parent_id));
        }
    }
    if let Some(keyword) = query
        .keyword
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        selector = selector.filter(document::Column::Title.like(format!("%{}%", keyword.trim())));
    }

    let paginator = selector
        .order_by_asc(document::Column::SortOrder)
        .order_by_desc(document::Column::UpdatedAt)
        .paginate(state.db(), u64::from(page_query.page_size()));
    let total = paginator.num_items().await? as i64;
    let rows = paginator
        .fetch_page(u64::from(page_query.page().saturating_sub(1)))
        .await?;

    let mut items = Vec::with_capacity(rows.len());
    for model in rows {
        items.push(meta(state, &model).await?);
    }
    Ok(PageResult::new(total, &page_query, items))
}

/// 查看文档元数据。
pub async fn get_document(
    state: &AppState,
    user_id: i64,
    doc_id: i64,
) -> AppResult<DocumentMetaDto> {
    let (model, _) = permissions::document_for_member(state.db(), doc_id, user_id).await?;
    meta(state, &model).await
}

/// 创建文档。
pub async fn create_document(
    state: &AppState,
    user_id: i64,
    space_id: i64,
    input: CreateDocumentInput,
) -> AppResult<DocumentMetaDto> {
    permissions::require_role(state.db(), space_id, user_id, SpaceRole::Editor).await?;
    let title = validation::document_title(&input.title)?;
    let format = input.format.unwrap_or_else(|| "markdown".to_owned());
    if format != "markdown" {
        return Err(validation::invalid("format", "v1 仅支持 markdown 格式"));
    }
    let parent_id = match input.parent_id.as_deref() {
        Some(value) if !value.trim().is_empty() => {
            Some(validate_parent(state, space_id, ids::parse_id(value, "parent_id")?, None).await?)
        }
        _ => None,
    };
    ensure_title_available(state, space_id, &title, None).await?;

    let now = Utc::now().fixed_offset();
    let sort_order = next_sort_order(state, space_id, parent_id).await?;
    let model = document::ActiveModel {
        id: Set(ids::next_id()),
        space_id: Set(space_id),
        parent_id: Set(parent_id),
        title: Set(title),
        format: Set(format),
        revision: Set(0),
        sort_order: Set(sort_order),
        content: Set(String::new()),
        created_by: Set(user_id),
        updated_by: Set(user_id),
        created_at: Set(now),
        updated_at: Set(now),
        deleted_at: Set(None),
    }
    .insert(state.db())
    .await?;
    meta(state, &model).await
}

/// 修改标题 / 父文档。
pub async fn patch_document(
    state: &AppState,
    user_id: i64,
    doc_id: i64,
    input: PatchDocumentInput,
) -> AppResult<DocumentMetaDto> {
    let (model, _) = permissions::document_for_member(state.db(), doc_id, user_id).await?;
    permissions::require_role(state.db(), model.space_id, user_id, SpaceRole::Editor).await?;

    let title = match input.title {
        Some(title) => Some(validation::document_title(&title)?),
        None => None,
    };
    if let Some(title) = title.as_deref() {
        ensure_title_available(state, model.space_id, title, Some(model.id)).await?;
    }
    let parent_id = match input.parent_id {
        Some(value) if value.trim().is_empty() => Some(None),
        Some(value) => Some(Some(
            validate_parent(
                state,
                model.space_id,
                ids::parse_id(&value, "parent_id")?,
                Some(model.id),
            )
            .await?,
        )),
        None => None,
    };
    let sort_order = match (input.sort_order, parent_id) {
        (Some(order), _) => Some(order),
        // 移动父节点但未显式排序时，放到新父节点末尾。
        (None, Some(new_parent)) if new_parent != model.parent_id => {
            Some(next_sort_order(state, model.space_id, new_parent).await?)
        }
        _ => None,
    };

    let mut active: document::ActiveModel = model.into();
    if let Some(title) = title {
        active.title = Set(title);
    }
    if let Some(parent_id) = parent_id {
        active.parent_id = Set(parent_id);
    }
    if let Some(sort_order) = sort_order {
        active.sort_order = Set(sort_order);
    }
    active.updated_by = Set(user_id);
    active.updated_at = Set(Utc::now().fixed_offset());
    let updated = active.update(state.db()).await?;
    meta(state, &updated).await
}

/// 软删除文档（进入回收站）。
pub async fn delete_document(state: &AppState, user_id: i64, doc_id: i64) -> AppResult<()> {
    let (model, _) = permissions::document_for_member(state.db(), doc_id, user_id).await?;
    permissions::require_role(state.db(), model.space_id, user_id, SpaceRole::Editor).await?;

    let space_id = model.space_id;
    let title = model.title.clone();
    let mut active: document::ActiveModel = model.into();
    active.deleted_at = Set(Some(Utc::now().fixed_offset()));
    active.updated_by = Set(user_id);
    active.updated_at = Set(Utc::now().fixed_offset());
    active.update(state.db()).await?;
    audit::record(
        state,
        space_id,
        user_id,
        "document.delete",
        "document",
        Some(doc_id),
        serde_json::json!({ "title": title }),
    )
    .await;
    Ok(())
}

/// 读取文档全量内容。
pub async fn get_content(
    state: &AppState,
    user_id: i64,
    doc_id: i64,
) -> AppResult<DocumentContentDto> {
    let (model, _) = permissions::document_for_member(state.db(), doc_id, user_id).await?;
    let updated_by = user_by_id(state, model.updated_by).await?;
    Ok(DocumentContentDto::from_model(&model, &updated_by))
}

/// 全量覆盖保存，生成新版本。
pub async fn put_content(
    state: &AppState,
    user_id: i64,
    doc_id: i64,
    input: PutContentInput,
) -> AppResult<DocumentContentDto> {
    let (model, _) = permissions::document_for_member(state.db(), doc_id, user_id).await?;
    permissions::require_role(state.db(), model.space_id, user_id, SpaceRole::Editor).await?;
    if input.content.len() > 10 * 1024 * 1024 {
        return Err(validation::invalid("content", "文档内容不能超过 10MB"));
    }

    if input.base_rev.is_some_and(|rev| rev != model.revision) {
        return Err(conflict_revision(model.revision));
    }
    let updated = save_content(state, user_id, model, input.content, input.create_version).await?;
    let updated_by = user_by_id(state, user_id).await?;
    Ok(DocumentContentDto::from_model(&updated, &updated_by))
}

/// 基于 `base_rev` 的局部更新（乐观锁）。
pub async fn patch_content(
    state: &AppState,
    user_id: i64,
    doc_id: i64,
    input: PatchContentInput,
) -> AppResult<RevisionResponse> {
    let (model, _) = permissions::document_for_member(state.db(), doc_id, user_id).await?;
    permissions::require_role(state.db(), model.space_id, user_id, SpaceRole::Editor).await?;

    if model.revision != input.base_rev {
        return Err(conflict_revision(model.revision));
    }
    let new_content = apply_ops(&model.content, &input.ops)?;
    if new_content.len() > 10 * 1024 * 1024 {
        return Err(validation::invalid("ops", "文档内容不能超过 10MB"));
    }

    let updated = save_content(state, user_id, model, new_content, input.create_version).await?;
    Ok(RevisionResponse {
        revision: updated.revision,
    })
}

async fn save_content(
    state: &AppState,
    user_id: i64,
    model: document::Model,
    content: String,
    create_version: Option<bool>,
) -> AppResult<document::Model> {
    let doc_id = model.id;
    // 旧客户端省略基线时，也要防止覆盖权限检查后发生的并发写入。
    let expected_rev = model.revision;
    let now = Utc::now().fixed_offset();
    let new_revision = expected_rev + 1;
    let txn = state.db().begin().await?;
    let updated = document::Entity::update_many()
        .col_expr(
            document::Column::Content,
            sea_orm::sea_query::Expr::value(content),
        )
        .col_expr(
            document::Column::Revision,
            sea_orm::sea_query::Expr::value(new_revision),
        )
        .col_expr(
            document::Column::UpdatedBy,
            sea_orm::sea_query::Expr::value(user_id),
        )
        .col_expr(
            document::Column::UpdatedAt,
            sea_orm::sea_query::Expr::value(now),
        )
        .filter(document::Column::Id.eq(doc_id))
        .filter(document::Column::Revision.eq(expected_rev))
        .filter(document::Column::DeletedAt.is_null())
        .exec(&txn)
        .await?;

    if updated.rows_affected == 0 {
        txn.rollback().await?;
        let latest = permissions::find_active_document(state.db(), doc_id).await?;
        return Err(conflict_revision(latest.revision));
    }

    let updated_model = permissions::find_active_document(&txn, doc_id).await?;
    if create_version.unwrap_or(true) {
        insert_version(&txn, &updated_model, user_id, None, now).await?;
    }
    txn.commit().await?;

    Ok(updated_model)
}

/// 回收站列表。
pub async fn list_trash(
    state: &AppState,
    user_id: i64,
    space_id: i64,
    query: &PageQuery,
) -> AppResult<PageResult<DocumentMetaDto>> {
    permissions::require_member(state.db(), space_id, user_id).await?;
    let paginator = document::Entity::find()
        .filter(document::Column::SpaceId.eq(space_id))
        .filter(document::Column::DeletedAt.is_not_null())
        .order_by_desc(document::Column::DeletedAt)
        .paginate(state.db(), u64::from(query.page_size()));
    let total = paginator.num_items().await? as i64;
    let rows = paginator
        .fetch_page(u64::from(query.page().saturating_sub(1)))
        .await?;
    let mut items = Vec::with_capacity(rows.len());
    for model in rows {
        items.push(meta(state, &model).await?);
    }
    Ok(PageResult::new(total, query, items))
}

/// 从回收站还原文档。
pub async fn restore_document(
    state: &AppState,
    user_id: i64,
    doc_id: i64,
) -> AppResult<DocumentMetaDto> {
    let (model, _) = permissions::deleted_document_for_member(state.db(), doc_id, user_id).await?;
    permissions::require_role(state.db(), model.space_id, user_id, SpaceRole::Editor).await?;
    ensure_title_available(state, model.space_id, &model.title, None).await?;

    let space_id = model.space_id;
    let title = model.title.clone();
    let mut active: document::ActiveModel = model.into();
    active.deleted_at = Set(None);
    active.updated_by = Set(user_id);
    active.updated_at = Set(Utc::now().fixed_offset());
    let updated = active.update(state.db()).await?;
    audit::record(
        state,
        space_id,
        user_id,
        "document.restore",
        "document",
        Some(doc_id),
        serde_json::json!({ "title": title }),
    )
    .await;
    meta(state, &updated).await
}

fn conflict_revision(revision: i64) -> AppError {
    AppError::ConflictWithDetails(
        "文档已被他人修改，请刷新后重试".to_owned(),
        serde_json::json!({ "revision": revision }),
    )
}

async fn meta(state: &AppState, model: &document::Model) -> AppResult<DocumentMetaDto> {
    let created_by = user_by_id(state, model.created_by).await?;
    let updated_by = user_by_id(state, model.updated_by).await?;
    Ok(DocumentMetaDto::from_model(model, &created_by, &updated_by))
}

async fn user_by_id(state: &AppState, id: i64) -> AppResult<user::Model> {
    user::Entity::find_by_id(id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("文档引用的用户 {id} 不存在")))
}

pub(crate) async fn ensure_title_available(
    state: &AppState,
    space_id: i64,
    title: &str,
    exclude_id: Option<i64>,
) -> AppResult<()> {
    let existing = document::Entity::find()
        .filter(document::Column::SpaceId.eq(space_id))
        .filter(document::Column::Title.eq(title))
        .filter(document::Column::DeletedAt.is_null())
        .one(state.db())
        .await?;
    if let Some(existing) = existing
        && Some(existing.id) != exclude_id
    {
        return Err(AppError::Conflict("同一空间内已存在同名文档".to_owned()));
    }
    Ok(())
}

async fn validate_parent(
    state: &AppState,
    space_id: i64,
    parent_id: i64,
    current_doc: Option<i64>,
) -> AppResult<i64> {
    if Some(parent_id) == current_doc {
        return Err(validation::invalid("parent_id", "父文档不能是文档自身"));
    }
    let parent = document::Entity::find_by_id(parent_id)
        .one(state.db())
        .await?
        .filter(|parent| parent.deleted_at.is_none())
        .ok_or_else(|| AppError::NotFound("父文档不存在".to_owned()))?;
    if parent.space_id != space_id {
        return Err(validation::invalid("parent_id", "父文档不属于当前空间"));
    }

    // 防止把父节点移到自己的后代下形成环。
    let mut cursor = parent.parent_id;
    let mut guard = 0;
    while let Some(ancestor_id) = cursor {
        if Some(ancestor_id) == current_doc {
            return Err(validation::invalid(
                "parent_id",
                "不能把文档移动到自己的子文档下",
            ));
        }
        guard += 1;
        if guard > 1000 {
            return Err(AppError::Conflict("文档目录层级异常".to_owned()));
        }
        cursor = document::Entity::find_by_id(ancestor_id)
            .one(state.db())
            .await?
            .and_then(|ancestor| ancestor.parent_id);
    }
    Ok(parent_id)
}

async fn next_sort_order(
    state: &AppState,
    space_id: i64,
    parent_id: Option<i64>,
) -> AppResult<i64> {
    let mut query = document::Entity::find()
        .filter(document::Column::SpaceId.eq(space_id))
        .filter(document::Column::DeletedAt.is_null());
    query = match parent_id {
        Some(parent_id) => query.filter(document::Column::ParentId.eq(parent_id)),
        None => query.filter(document::Column::ParentId.is_null()),
    };
    let max = query
        .order_by_desc(document::Column::SortOrder)
        .one(state.db())
        .await?
        .map(|document| document.sort_order)
        .unwrap_or(0);
    Ok(max + 1)
}

/// 把局部操作应用到 Markdown 内容（偏移按 Unicode 字符计算）。
pub fn apply_ops(content: &str, ops: &[ContentOp]) -> AppResult<String> {
    let mut chars: Vec<char> = content.chars().collect();
    for op in ops {
        match op {
            ContentOp::Replace { start, end, text } => {
                if start > end || *end > chars.len() {
                    return Err(invalid_range());
                }
                chars.splice(*start..*end, text.chars());
            }
            ContentOp::Insert { pos, text } => {
                if *pos > chars.len() {
                    return Err(invalid_range());
                }
                chars.splice(*pos..*pos, text.chars());
            }
            ContentOp::Delete { start, end } => {
                if start > end || *end > chars.len() {
                    return Err(invalid_range());
                }
                chars.drain(*start..*end);
            }
        }
    }
    Ok(chars.into_iter().collect())
}

fn invalid_range() -> AppError {
    AppError::Validation(vec![FieldError::new("ops", "操作偏移超出文档范围")])
}

/// 在事务内写入版本快照。
pub(crate) async fn insert_version<C: ConnectionTrait>(
    db: &C,
    document: &document::Model,
    saved_by: i64,
    note: Option<String>,
    now: chrono::DateTime<chrono::FixedOffset>,
) -> AppResult<()> {
    let size_bytes = document.content.len() as i64;
    document_version::ActiveModel {
        id: Set(ids::next_id()),
        doc_id: Set(document.id),
        version: Set(document.revision),
        title: Set(document.title.clone()),
        content: Set(document.content.clone()),
        note: Set(note),
        size_bytes: Set(size_bytes),
        saved_by: Set(saved_by),
        saved_at: Set(now),
    }
    .insert(db)
    .await?;
    Ok(())
}

/// 供版本模块复用：把文档映射为内容响应。
pub async fn content_response(
    state: &AppState,
    document: &document::Model,
) -> AppResult<DocumentContentDto> {
    let updated_by = user_by_id(state, document.updated_by).await?;
    Ok(DocumentContentDto::from_model(document, &updated_by))
}

/// 供 diff / 版本模块复用的文档读取。
pub async fn document_by_id(state: &AppState, document_id: i64) -> AppResult<document::Model> {
    permissions::find_active_document(state.db(), document_id).await
}
