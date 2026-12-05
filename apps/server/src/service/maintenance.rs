//! 后台维护任务：清理超过 30 天的回收站文档。
//!
//! 版本保留策略（最近 N 个 + 每日快照）后续按文档量再引入；当前先保证
//! 软删除数据不会无限增长。

use std::time::Duration;

use chrono::Utc;
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};

use crate::entities::{document, login_challenge, refresh_token};
use crate::error::AppResult;

/// 回收站保留天数（与 docs/api.md §5.4 一致）。
pub const TRASH_RETENTION_DAYS: i64 = 30;

/// 启动周期性清理任务；服务启动时调用一次。
pub fn spawn_cleanup(db: DatabaseConnection) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(6 * 60 * 60));
        loop {
            interval.tick().await;
            match cleanup(&db).await {
                Ok(removed) if removed > 0 => {
                    tracing::info!(removed, "removed expired documents from trash");
                }
                Ok(_) => {}
                Err(error) => tracing::error!(%error, "trash cleanup failed"),
            }
        }
    });
}

/// 删除超过保留期的回收站文档；返回删除数量。
pub async fn cleanup(db: &DatabaseConnection) -> AppResult<u64> {
    let now = Utc::now().fixed_offset();
    let cutoff = now - chrono::Duration::days(TRASH_RETENTION_DAYS);

    // 过期的登录挑战与刷新令牌没有保留价值。
    login_challenge::Entity::delete_many()
        .filter(login_challenge::Column::ExpiresAt.lt(now))
        .exec(db)
        .await?;
    refresh_token::Entity::delete_many()
        .filter(refresh_token::Column::ExpiresAt.lt(now))
        .exec(db)
        .await?;

    let result = document::Entity::delete_many()
        .filter(document::Column::DeletedAt.is_not_null())
        .filter(document::Column::DeletedAt.lt(cutoff))
        .exec(db)
        .await?;
    Ok(result.rows_affected)
}
