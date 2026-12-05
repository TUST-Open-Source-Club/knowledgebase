//! 雪花 ID：应用层生成 64 位有序唯一 ID，不依赖数据库自增。
//!
//! 结构（与 Twitter Snowflake 对齐）：
//! `41 位毫秒时间戳 | 10 位工作节点 | 12 位序列号`。
//! 单实例默认工作节点为 1，同一毫秒内最多生成 4096 个 ID。

use std::sync::{LazyLock, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::error::{AppError, AppResult};

/// 自定义纪元：2025-01-01T00:00:00Z，保证 41 位时间戳够用约 69 年。
const EPOCH_MS: i64 = 1_735_689_600_000;
const WORKER_ID: i64 = 1;
const SEQUENCE_BITS: u32 = 12;
const WORKER_BITS: u32 = 10;
const MAX_SEQUENCE: i64 = (1 << SEQUENCE_BITS) - 1;

struct Generator {
    last_ms: i64,
    sequence: i64,
}

impl Generator {
    fn next(&mut self) -> i64 {
        let now = current_millis();
        if now > self.last_ms {
            self.last_ms = now;
            self.sequence = 0;
        } else {
            self.sequence += 1;
            if self.sequence > MAX_SEQUENCE {
                // 同一毫秒序列号用尽：自旋到下一毫秒。
                while current_millis() <= self.last_ms {
                    std::thread::sleep(Duration::from_micros(50));
                }
                self.last_ms = current_millis();
                self.sequence = 0;
            }
        }

        ((self.last_ms - EPOCH_MS) << (WORKER_BITS + SEQUENCE_BITS))
            | (WORKER_ID << SEQUENCE_BITS)
            | self.sequence
    }
}

static GENERATOR: LazyLock<Mutex<Generator>> = LazyLock::new(|| {
    Mutex::new(Generator {
        last_ms: 0,
        sequence: 0,
    })
});

/// 生成下一个雪花 ID。
pub fn next_id() -> i64 {
    let mut generator = GENERATOR.lock().expect("雪花 ID 生成器锁被污染");
    generator.next()
}

/// 把路径 / 请求体中的字符串 ID 解析为 `i64`。
pub fn parse_id(value: &str, field: &str) -> AppResult<i64> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(vec![crate::error::FieldError::new(
            field,
            "ID 不能为空",
        )]));
    }
    trimmed.parse::<i64>().map_err(|_| {
        AppError::Validation(vec![crate::error::FieldError::new(field, "ID 格式不正确")])
    })
}

fn current_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_increasing() {
        let first = next_id();
        let second = next_id();
        assert!(first > 0);
        assert!(second > first);
    }

    #[test]
    fn parse_id_rejects_invalid_values() {
        assert!(parse_id("abc", "id").is_err());
        assert_eq!(parse_id("42", "id").unwrap(), 42);
    }
}
