//! Yjs 实时协作房间与一次性 WebSocket 票据。
//!
//! 每个文档对应一个 `yrs::Doc` / `BroadcastGroup`，使用 y-websocket 兼容协议在
//! 客户端之间广播 Yjs 更新与 awareness（在线状态）。内容每 10 秒回写数据库，
//! 生成一个协作版本；普通 REST 保存仍走乐观锁。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::{Mutex, RwLock};
use yrs::Doc;
use yrs::sync::Awareness;
use yrs_axum::broadcast::BroadcastGroup;

use crate::error::{AppError, AppResult};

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

    /// 取出或创建文档房间。
    ///
    /// Y.Doc 由客户端 Milkdown collab 插件用当前 Markdown 初始化，服务端只负责
    /// 广播 Yjs 更新与 awareness；正文通过 REST 自动保存回数据库。
    pub async fn room(&self, doc_id: i64) -> AppResult<Arc<BroadcastGroup>> {
        let mut rooms = self.rooms.lock().await;
        if let Some(room) = rooms.get(&doc_id) {
            return Ok(room.clone());
        }

        let awareness = Arc::new(RwLock::new(Awareness::new(Doc::new())));
        let group = Arc::new(BroadcastGroup::new(awareness, 64).await);
        rooms.insert(doc_id, group.clone());
        Ok(group)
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
