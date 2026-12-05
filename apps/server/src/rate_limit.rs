//! 轻量内存限流：登录 / 注册 / TOTP 校验按邮箱或挑战维度限制频率。
//!
//! 单实例足够社团初期使用；多实例部署时应迁移到 Redis（P2，见 architecture.md）。

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::error::{AppError, AppResult};

/// 固定窗口限流器。
#[derive(Debug)]
pub struct RateLimiter {
    hits: Mutex<HashMap<String, Vec<Instant>>>,
}

impl RateLimiter {
    /// 创建空的限流器。
    pub fn new() -> Self {
        Self {
            hits: Mutex::new(HashMap::new()),
        }
    }

    /// 记录一次请求；超过 `max` 次 / `window` 时返回 `429 RATE_LIMITED`。
    pub fn check(&self, key: &str, max: usize, window: Duration) -> AppResult<()> {
        let now = Instant::now();
        let mut hits = self.hits.lock().expect("限流器锁被污染");
        let entries = hits.entry(key.to_owned()).or_default();
        entries.retain(|instant| now.duration_since(*instant) < window);
        if entries.len() >= max {
            return Err(AppError::RateLimited("请求过于频繁，请稍后再试".to_owned()));
        }
        entries.push(now);
        Ok(())
    }
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_after_limit() {
        let limiter = RateLimiter::new();
        for _ in 0..3 {
            limiter
                .check("login:a@example.com", 3, Duration::from_secs(60))
                .unwrap();
        }
        assert!(
            limiter
                .check("login:a@example.com", 3, Duration::from_secs(60))
                .is_err()
        );
        assert!(
            limiter
                .check("login:b@example.com", 3, Duration::from_secs(60))
                .is_ok()
        );
    }
}
