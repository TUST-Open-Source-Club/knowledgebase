//! 共享应用状态：`axum` 的 handler 通过 `State<AppState>` 取用。

use std::sync::Arc;

use sea_orm::DatabaseConnection;

use crate::collab::CollabHub;
use crate::config::AppConfig;
use crate::rate_limit::RateLimiter;

/// 所有 handler 共享的只读状态，克隆代价很低。
#[derive(Clone)]
pub struct AppState {
    /// SeaORM 连接池。
    pub db: DatabaseConnection,
    /// 运行期配置。
    pub config: AppConfig,
    /// 登录 / 注册等敏感接口的内存限流器。
    pub rate_limiter: Arc<RateLimiter>,
    /// Yjs 实时协作房间与票据。
    pub collab: Arc<CollabHub>,
}

impl AppState {
    /// 由连接池与配置构造状态。
    pub fn new(db: DatabaseConnection, config: AppConfig) -> Self {
        Self {
            db,
            config,
            rate_limiter: Arc::new(RateLimiter::new()),
            collab: Arc::new(CollabHub::new()),
        }
    }

    /// 数据库连接池。
    pub fn db(&self) -> &DatabaseConnection {
        &self.db
    }

    /// 运行期配置。
    pub fn config(&self) -> &AppConfig {
        &self.config
    }

    /// 敏感接口限流器。
    pub fn rate_limiter(&self) -> &RateLimiter {
        &self.rate_limiter
    }
}
