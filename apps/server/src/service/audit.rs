//! 空间操作审计：关键操作留痕（P2）。

use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, Set,
};
use serde_json::{Value, json};

use crate::dto::{AuditLogDto, PageQuery, PageResult};
use crate::entities::{audit_log, user};
use crate::error::{AppError, AppResult};
use crate::ids;
use crate::service::permissions;
use crate::state::AppState;

/// 记录一条审计日志；写入失败只记日志，不阻断业务操作。
pub async fn record(
    state: &AppState,
    space_id: i64,
    actor_id: i64,
    action: &str,
    target_type: &str,
    target_id: Option<i64>,
    details: Value,
) {
    let result = async {
        audit_log::ActiveModel {
            id: Set(ids::next_id()),
            space_id: Set(space_id),
            actor_id: Set(actor_id),
            action: Set(action.to_owned()),
            target_type: Set(target_type.to_owned()),
            target_id: Set(target_id),
            details: Set(Some(details.to_string())),
            created_at: Set(chrono::Utc::now().fixed_offset()),
        }
        .insert(state.db())
        .await?;
        Ok::<(), sea_orm::DbErr>(())
    }
    .await;

    if let Err(error) = result {
        tracing::error!(%error, space_id, action, "write audit log failed");
    }
}

/// 分页查询空间审计日志（OWNER / ADMIN）。
pub async fn list(
    state: &AppState,
    user_id: i64,
    space_id: i64,
    query: &PageQuery,
) -> AppResult<PageResult<AuditLogDto>> {
    permissions::require_role(state.db(), space_id, user_id, crate::dto::SpaceRole::Admin).await?;
    let paginator = audit_log::Entity::find()
        .filter(audit_log::Column::SpaceId.eq(space_id))
        .order_by_desc(audit_log::Column::CreatedAt)
        .paginate(state.db(), u64::from(query.page_size()));
    let total = paginator.num_items().await? as i64;
    let rows = paginator
        .fetch_page(u64::from(query.page().saturating_sub(1)))
        .await?;

    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        let actor = user::Entity::find_by_id(row.actor_id)
            .one(state.db())
            .await?
            .ok_or_else(|| AppError::Internal(anyhow::anyhow!("审计日志引用的用户不存在")))?;
        let details = row
            .details
            .as_deref()
            .and_then(|value| serde_json::from_str::<Value>(value).ok());
        items.push(AuditLogDto {
            id: row.id.to_string(),
            space_id: row.space_id.to_string(),
            actor: crate::dto::UserBrief::from(&actor),
            action: row.action,
            target_type: row.target_type,
            target_id: row.target_id.map(|id| id.to_string()),
            details,
            created_at: crate::dto::format_time(&row.created_at),
        });
    }
    Ok(PageResult::new(total, query, items))
}

/// 审计详情辅助：把可选字段组装成 JSON。
pub fn details(value: Value) -> Value {
    if value.is_null() { json!({}) } else { value }
}
