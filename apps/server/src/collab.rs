//! Yjs 实时协作房间与一次性 WebSocket 票据。
//!
//! 每个文档对应一个 `yrs::Doc` / `BroadcastGroup`，使用 y-websocket 兼容协议在
//! 客户端之间广播 Yjs 更新与 awareness（在线状态）。内容每 10 秒回写数据库，
//! 生成一个协作版本；普通 REST 保存仍走乐观锁。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::{Mutex, RwLock};
use yrs::sync::Awareness;
use yrs::types::{GetString, Text};
use yrs::{Doc, Transact};
use yrs_axum::broadcast::BroadcastGroup;

use chrono::Utc;
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, TransactionTrait};

use crate::entities::document;
use crate::error::{AppError, AppResult};
use crate::service::documents;

/// 一次性 WebSocket 票据，30 秒内有效。
#[derive(Debug)]
struct Ticket {
    doc_id: i64,
    user_id: i64,
    expires_at: Instant,
    used: bool,
}

/// 协作中心：房间 + 票据。
pub struct CollabHub {
    rooms: Mutex<HashMap<i64, Arc<BroadcastGroup>>>,
    tickets: Mutex<HashMap<String, Ticket>>,
}

impl CollabHub {
    pub fn new() -> Self {
        Self {
            rooms: Mutex::new(HashMap::new()),
            tickets: Mutex::new(HashMap::new()),
        }
    }

    /// 取出或创建文档房间，并用数据库中的 Markdown 初始化 Y.Text。
    pub async fn room(&self, document: &document::Model) -> AppResult<Arc<BroadcastGroup>> {
        let mut rooms = self.rooms.lock().await;
        if let Some(room) = rooms.get(&document.id) {
            return Ok(room.clone());
        }

        let doc = Doc::new();
        {
            let text = doc.get_or_insert_text("markdown");
            let mut txn = doc.transact_mut();
            text.insert(&mut txn, 0, &document.content);
        }
        let awareness = Arc::new(RwLock::new(Awareness::new(doc)));
        let group = Arc::new(BroadcastGroup::new(awareness, 64).await);
        rooms.insert(document.id, group.clone());
        Ok(group)
    }

    /// 当前活跃房间的文档 ID 列表。
    pub async fn room_ids(&self) -> Vec<i64> {
        self.rooms.lock().await.keys().copied().collect()
    }

    /// 读取某个房间当前的 Markdown 文本。
    pub async fn text(&self, doc_id: i64) -> Option<String> {
        let rooms = self.rooms.lock().await;
        let room = rooms.get(&doc_id)?;
        let awareness = room.awareness().read().await;
        let doc = awareness.doc();
        let text = doc.get_or_insert_text("markdown");
        let txn = doc.transact();
        Some(text.get_string(&txn))
    }

    /// 签发一次性票据。
    pub async fn issue_ticket(&self, doc_id: i64, user_id: i64) -> AppResult<String> {
        let token = crate::crypto::random_hex(24);
        let mut tickets = self.tickets.lock().await;
        tickets.retain(|_, ticket| !ticket.used && ticket.expires_at > Instant::now());
        tickets.insert(
            token.clone(),
            Ticket {
                doc_id,
                user_id,
                expires_at: Instant::now() + Duration::from_secs(30),
                used: false,
            },
        );
        Ok(token)
    }

    /// 消费票据，返回用户 ID；票据一次性且 30 秒过期。
    pub async fn consume_ticket(&self, token: &str, doc_id: i64) -> AppResult<i64> {
        let mut tickets = self.tickets.lock().await;
        let ticket = tickets
            .get_mut(token)
            .ok_or_else(|| AppError::Unauthorized("连接票据无效".to_owned()))?;
        if ticket.used || ticket.expires_at <= Instant::now() || ticket.doc_id != doc_id {
            return Err(AppError::Unauthorized("连接票据无效或已过期".to_owned()));
        }
        ticket.used = true;
        Ok(ticket.user_id)
    }

    /// 从房间中移除（文档删除 / 服务关闭）。
    pub async fn remove_room(&self, doc_id: i64) {
        self.rooms.lock().await.remove(&doc_id);
    }
}

impl Default for CollabHub {
    fn default() -> Self {
        Self::new()
    }
}

/// 每 30 秒把活跃房间的 Y.Text 回写数据库，生成协作版本。
pub fn spawn_persistence(db: DatabaseConnection, hub: Arc<CollabHub>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(30));
        loop {
            interval.tick().await;
            for doc_id in hub.room_ids().await {
                let Some(text) = hub.text(doc_id).await else {
                    continue;
                };
                if let Err(error) = persist(&db, doc_id, text).await {
                    tracing::error!(%error, doc_id, "persist collaborative content failed");
                }
            }
        }
    });
}

async fn persist(db: &DatabaseConnection, doc_id: i64, text: String) -> AppResult<()> {
    let Some(document) = document::Entity::find_by_id(doc_id)
        .one(db)
        .await?
        .filter(|document| document.deleted_at.is_none())
    else {
        return Ok(());
    };
    if document.content == text {
        return Ok(());
    }

    let now = Utc::now().fixed_offset();
    let txn = db.begin().await?;
    let updated = document::Entity::update_many()
        .col_expr(
            document::Column::Content,
            sea_orm::sea_query::Expr::value(text),
        )
        .col_expr(
            document::Column::Revision,
            sea_orm::sea_query::Expr::value(document.revision + 1),
        )
        .col_expr(
            document::Column::UpdatedAt,
            sea_orm::sea_query::Expr::value(now),
        )
        .filter(document::Column::Id.eq(doc_id))
        .filter(document::Column::Revision.eq(document.revision))
        .filter(document::Column::DeletedAt.is_null())
        .exec(&txn)
        .await?;
    if updated.rows_affected == 0 {
        txn.rollback().await?;
        return Ok(());
    }
    let model = crate::service::permissions::find_active_document(&txn, doc_id).await?;
    documents::insert_version(
        &txn,
        &model,
        model.updated_by,
        Some("实时协作自动保存".to_owned()),
        now,
    )
    .await?;
    txn.commit().await?;
    Ok(())
}
