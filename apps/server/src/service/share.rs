//! 文档 / 空间公开只读分享（P2）。

use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, Set,
};

use crate::dto::{
    DocumentContentDto, DocumentMetaDto, PageQuery, PageResult, PublicDocumentDto, PublicSpaceDto,
    PublicSpaceSummary, ShareLinkDto, SpaceDto, SpaceRole,
};
use crate::entities::{document, share_link, space, user};
use crate::error::{AppError, AppResult};
use crate::ids;
use crate::service::{audit, permissions};
use crate::state::AppState;

/// 创建文档分享链接；已存在则复用。
pub async fn share_document(
    state: &AppState,
    user_id: i64,
    doc_id: i64,
) -> AppResult<ShareLinkDto> {
    let (document, _) = permissions::document_for_member(state.db(), doc_id, user_id).await?;
    permissions::require_role(state.db(), document.space_id, user_id, SpaceRole::Editor).await?;

    if let Some(existing) = share_link::Entity::find()
        .filter(share_link::Column::DocId.eq(document.id))
        .one(state.db())
        .await?
    {
        return Ok(link_dto(&existing, "document", document.id));
    }

    let model = share_link::ActiveModel {
        id: Set(ids::next_id()),
        token: Set(new_token()),
        doc_id: Set(Some(document.id)),
        space_id: Set(None),
        created_by: Set(user_id),
        created_at: Set(Utc::now().fixed_offset()),
    }
    .insert(state.db())
    .await?;
    audit::record(
        state,
        document.space_id,
        user_id,
        "share.create",
        "document",
        Some(document.id),
        serde_json::json!({ "token": model.token }),
    )
    .await;
    Ok(link_dto(&model, "document", document.id))
}

/// 撤销文档分享链接。
pub async fn revoke_document_share(state: &AppState, user_id: i64, doc_id: i64) -> AppResult<()> {
    let (document, _) = permissions::document_for_member(state.db(), doc_id, user_id).await?;
    permissions::require_role(state.db(), document.space_id, user_id, SpaceRole::Editor).await?;
    share_link::Entity::delete_many()
        .filter(share_link::Column::DocId.eq(document.id))
        .exec(state.db())
        .await?;
    audit::record(
        state,
        document.space_id,
        user_id,
        "share.revoke",
        "document",
        Some(document.id),
        serde_json::Value::Null,
    )
    .await;
    Ok(())
}

/// 创建空间分享链接；已存在则复用。
pub async fn share_space(state: &AppState, user_id: i64, space_id: i64) -> AppResult<ShareLinkDto> {
    permissions::require_role(state.db(), space_id, user_id, SpaceRole::Admin).await?;
    if let Some(existing) = share_link::Entity::find()
        .filter(share_link::Column::SpaceId.eq(space_id))
        .one(state.db())
        .await?
    {
        return Ok(link_dto(&existing, "space", space_id));
    }

    let model = share_link::ActiveModel {
        id: Set(ids::next_id()),
        token: Set(new_token()),
        doc_id: Set(None),
        space_id: Set(Some(space_id)),
        created_by: Set(user_id),
        created_at: Set(Utc::now().fixed_offset()),
    }
    .insert(state.db())
    .await?;
    audit::record(
        state,
        space_id,
        user_id,
        "share.create",
        "space",
        Some(space_id),
        serde_json::json!({ "token": model.token }),
    )
    .await;
    Ok(link_dto(&model, "space", space_id))
}

/// 撤销空间分享链接。
pub async fn revoke_space_share(state: &AppState, user_id: i64, space_id: i64) -> AppResult<()> {
    permissions::require_role(state.db(), space_id, user_id, SpaceRole::Admin).await?;
    share_link::Entity::delete_many()
        .filter(share_link::Column::SpaceId.eq(space_id))
        .exec(state.db())
        .await?;
    audit::record(
        state,
        space_id,
        user_id,
        "share.revoke",
        "space",
        Some(space_id),
        serde_json::Value::Null,
    )
    .await;
    Ok(())
}

/// 首页公开空间列表：只列出创建了空间分享链接的空间。
pub async fn public_spaces(
    state: &AppState,
    query: &PageQuery,
) -> AppResult<PageResult<PublicSpaceSummary>> {
    let paginator = share_link::Entity::find()
        .filter(share_link::Column::SpaceId.is_not_null())
        .order_by_desc(share_link::Column::CreatedAt)
        .paginate(state.db(), u64::from(query.page_size()));
    let total = paginator.num_items().await? as i64;
    let rows = paginator
        .fetch_page(u64::from(query.page().saturating_sub(1)))
        .await?;

    let mut items = Vec::with_capacity(rows.len());
    for link in rows {
        let Some(space_id) = link.space_id else {
            continue;
        };
        let Some(space) = space::Entity::find_by_id(space_id).one(state.db()).await? else {
            continue;
        };
        let doc_count = document::Entity::find()
            .filter(document::Column::SpaceId.eq(space_id))
            .filter(document::Column::DeletedAt.is_null())
            .count(state.db())
            .await? as i64;
        items.push(PublicSpaceSummary {
            token: link.token,
            space_id: space.id.to_string(),
            name: space.name,
            description: space.description,
            doc_count,
            updated_at: crate::dto::format_time(&space.updated_at),
        });
    }
    Ok(PageResult::new(total, query, items))
}

/// 公开读取文档（无需登录）。
pub async fn public_document(state: &AppState, token: &str) -> AppResult<PublicDocumentDto> {
    let link = find_link(state, token).await?;
    let doc_id = link
        .doc_id
        .ok_or_else(|| AppError::NotFound("分享链接不存在".to_owned()))?;
    let document = permissions::find_active_document(state.db(), doc_id).await?;
    let created_by = user_by_id(state, document.created_by).await?;
    let updated_by = user_by_id(state, document.updated_by).await?;
    let meta = DocumentMetaDto::from_model(&document, &created_by, &updated_by);
    let content = DocumentContentDto::from_model(&document, &updated_by);
    Ok(PublicDocumentDto {
        document: meta,
        content,
    })
}

/// 公开读取空间（无需登录）。
pub async fn public_space(state: &AppState, token: &str) -> AppResult<PublicSpaceDto> {
    let link = find_link(state, token).await?;
    let space_id = link
        .space_id
        .ok_or_else(|| AppError::NotFound("分享链接不存在".to_owned()))?;
    let space = permissions::find_space(state.db(), space_id).await?;
    let rows = document::Entity::find()
        .filter(document::Column::SpaceId.eq(space_id))
        .filter(document::Column::DeletedAt.is_null())
        .order_by_asc(document::Column::SortOrder)
        .order_by_desc(document::Column::UpdatedAt)
        .all(state.db())
        .await?;

    let mut documents = Vec::with_capacity(rows.len());
    for document in rows {
        let created_by = user_by_id(state, document.created_by).await?;
        let updated_by = user_by_id(state, document.updated_by).await?;
        documents.push(DocumentMetaDto::from_model(
            &document,
            &created_by,
            &updated_by,
        ));
    }
    Ok(PublicSpaceDto {
        space: SpaceDto::from_model(&space, "VIEWER".to_owned(), documents.len() as i64),
        documents,
    })
}

/// 通过空间分享 token 读取其中一篇文档。
pub async fn public_space_document(
    state: &AppState,
    token: &str,
    doc_id: i64,
) -> AppResult<PublicDocumentDto> {
    let link = find_link(state, token).await?;
    let space_id = link
        .space_id
        .ok_or_else(|| AppError::NotFound("分享链接不存在".to_owned()))?;
    let document = permissions::find_active_document(state.db(), doc_id).await?;
    if document.space_id != space_id {
        return Err(AppError::NotFound("文档不存在".to_owned()));
    }
    let created_by = user_by_id(state, document.created_by).await?;
    let updated_by = user_by_id(state, document.updated_by).await?;
    Ok(PublicDocumentDto {
        document: DocumentMetaDto::from_model(&document, &created_by, &updated_by),
        content: DocumentContentDto::from_model(&document, &updated_by),
    })
}

async fn find_link(state: &AppState, token: &str) -> AppResult<share_link::Model> {
    share_link::Entity::find()
        .filter(share_link::Column::Token.eq(token))
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("分享链接不存在或已撤销".to_owned()))
}

fn new_token() -> String {
    crate::crypto::random_hex(32)
}

fn link_dto(link: &share_link::Model, resource_type: &str, resource_id: i64) -> ShareLinkDto {
    let url = if link.doc_id.is_some() {
        format!("/api/v1/public/documents/{}", link.token)
    } else {
        format!("/api/v1/public/spaces/{}", link.token)
    };
    ShareLinkDto {
        token: link.token.clone(),
        url,
        resource_type: resource_type.to_owned(),
        resource_id: resource_id.to_string(),
        created_at: crate::dto::format_time(&link.created_at),
    }
}

async fn user_by_id(state: &AppState, id: i64) -> AppResult<user::Model> {
    user::Entity::find_by_id(id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("分享资源引用的用户 {id} 不存在")))
}
