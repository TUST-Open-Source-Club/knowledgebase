//! 全文搜索：按标题 / 正文搜索当前用户有权限的文档（P1）。
//!
//! v1 使用数据库 `LIKE` 过滤并在应用层生成高亮片段；数据量增大后再评估
//! 数据库全文索引或独立搜索引擎。

use sea_orm::{ColumnTrait, Condition, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder};

use crate::dto::{PageQuery, PageResult, SearchHit};
use crate::entities::{document, space_member};
use crate::error::AppResult;
use crate::ids;
use crate::service::permissions;
use crate::state::AppState;
use crate::validation;

/// 搜索当前用户可见的文档。
pub async fn search(
    state: &AppState,
    user_id: i64,
    q: &str,
    space_id: Option<&str>,
    query: &PageQuery,
) -> AppResult<PageResult<SearchHit>> {
    let keyword = q.trim();
    if keyword.is_empty() {
        return Ok(PageResult::new(0, query, Vec::new()));
    }
    if keyword.chars().count() > 100 {
        return Err(validation::invalid("q", "搜索关键词不能超过 100 个字符"));
    }

    let space_ids: Vec<i64> = match space_id.filter(|value| !value.trim().is_empty()) {
        Some(value) => {
            let id = ids::parse_id(value, "space_id")?;
            permissions::require_member(state.db(), id, user_id).await?;
            vec![id]
        }
        None => space_member::Entity::find()
            .filter(space_member::Column::UserId.eq(user_id))
            .all(state.db())
            .await?
            .into_iter()
            .map(|member| member.space_id)
            .collect(),
    };

    if space_ids.is_empty() {
        return Ok(PageResult::new(0, query, Vec::new()));
    }

    let pattern = format!("%{keyword}%");
    let selector = document::Entity::find()
        .filter(document::Column::SpaceId.is_in(space_ids))
        .filter(document::Column::DeletedAt.is_null())
        .filter(
            Condition::any()
                .add(document::Column::Title.like(pattern.clone()))
                .add(document::Column::Content.like(pattern)),
        );

    let total = selector.clone().count(state.db()).await? as i64;
    let rows = selector
        .order_by_desc(document::Column::UpdatedAt)
        .paginate(state.db(), u64::from(query.page_size()))
        .fetch_page(u64::from(query.page().saturating_sub(1)))
        .await?;

    let items = rows
        .into_iter()
        .map(|document| SearchHit {
            doc_id: document.id.to_string(),
            space_id: document.space_id.to_string(),
            doc_title: document.title.clone(),
            snippet: snippet(&document.content, keyword),
            updated_at: crate::dto::format_time(&document.updated_at),
        })
        .collect();
    Ok(PageResult::new(total, query, items))
}

fn snippet(content: &str, keyword: &str) -> String {
    let chars: Vec<char> = content.chars().collect();
    let keyword_len = keyword.chars().count();
    let lower = content.to_lowercase();
    let keyword_lower = keyword.to_lowercase();
    let byte_pos = lower.find(&keyword_lower).unwrap_or(0);
    let char_pos = content[..byte_pos].chars().count();

    let start = char_pos.saturating_sub(40);
    let end = (char_pos + keyword_len + 60).min(chars.len());
    let raw: String = chars[start..end].iter().collect();
    let raw_lower = raw.to_lowercase();

    if let Some(pos) = raw_lower.find(&keyword_lower) {
        let match_end = (pos + keyword.len()).min(raw.len());
        if raw.is_char_boundary(pos) && raw.is_char_boundary(match_end) {
            return format!(
                "{}<mark>{}</mark>{}",
                escape(&raw[..pos]),
                escape(&raw[pos..match_end]),
                escape(&raw[match_end..])
            );
        }
    }
    escape(&raw)
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippet_highlights_and_escapes() {
        let text = "<script> hello world";
        let snippet = snippet(text, "hello");
        assert!(snippet.contains("<mark>hello</mark>"));
        assert!(snippet.contains("&lt;script&gt;"));
    }
}
