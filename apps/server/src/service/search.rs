//! 全文搜索：按标题 / 正文搜索当前用户有权限的文档（P1）。
//!
//! v1 使用数据库 `LIKE` 过滤并在应用层生成高亮片段；数据量增大后再评估
//! 数据库全文索引或独立搜索引擎。

use sea_orm::sea_query::LikeExpr;
use sea_orm::{ColumnTrait, Condition, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder};

use crate::dto::{PageQuery, PageResult, SearchHit};
use crate::entities::document;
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
        None => permissions::accessible_space_ids(state.db(), user_id).await?,
    };

    if space_ids.is_empty() {
        return Ok(PageResult::new(0, query, Vec::new()));
    }

    let escaped = keyword
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    let like = LikeExpr::new(format!("%{escaped}%")).escape('\\');
    let selector = document::Entity::find()
        .filter(document::Column::SpaceId.is_in(space_ids))
        .filter(document::Column::DeletedAt.is_null())
        .filter(
            Condition::any()
                .add(document::Column::Title.like(like.clone()))
                .add(document::Column::Content.like(like)),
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
    let keyword_lower = keyword.to_lowercase();
    let Some(pos) = content.to_lowercase().find(&keyword_lower) else {
        return escape(
            &content
                .chars()
                .take(keyword.chars().count() + 60)
                .collect::<String>(),
        );
    };

    // İ 等字符小写后会展开，命中展开结果的一部分也要高亮整个原字符。
    let mut offset = 0;
    let mut before = 0usize;
    let mut matched = 0;
    for ch in content.chars() {
        offset += ch.to_lowercase().map(char::len_utf8).sum::<usize>();
        if offset <= pos {
            before += 1;
        } else {
            matched += 1;
        }
        if offset >= pos + keyword_lower.len() {
            break;
        }
    }

    let mut chars = content.chars().skip(before.saturating_sub(40));
    format!(
        "{}<mark>{}</mark>{}",
        escape(&chars.by_ref().take(before.min(40)).collect::<String>()),
        escape(&chars.by_ref().take(matched).collect::<String>()),
        escape(&chars.take(60).collect::<String>())
    )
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
    fn snippet_handles_expansion_before_and_after_match() {
        assert_eq!(
            snippet("<İ中文İ&>", "中文"),
            "&lt;İ<mark>中文</mark>İ&amp;&gt;"
        );
        assert_eq!(snippet("中文İ", "中文"), "<mark>中文</mark>İ");
    }

    #[test]
    fn snippet_marks_original_chars_for_expanded_keyword() {
        assert_eq!(
            snippet("前İ&文后", "i\u{307}&文"),
            "前<mark>İ&amp;文</mark>后"
        );
        assert_eq!(snippet("中İ文", "i"), "中<mark>İ</mark>文");
        assert_eq!(snippet("中i\u{307}文", "İ"), "中<mark>i\u{307}</mark>文");
    }

    #[test]
    fn snippet_falls_back_to_escaped_prefix_without_body_match() {
        let content = format!("<İ>{}", "文".repeat(70));
        assert_eq!(
            snippet(&content, "标题"),
            format!("&lt;İ&gt;{}", "文".repeat(59))
        );
    }

    #[test]
    fn snippet_truncates_long_content_window_around_unicode_match() {
        let content = format!("{}İ中文{}", "甲".repeat(45), "乙".repeat(70));
        let result = snippet(&content, "中文");
        let expected_prefix = format!("{}İ", "甲".repeat(39));
        let expected_suffix = "乙".repeat(60);
        assert_eq!(
            result,
            format!("{expected_prefix}<mark>中文</mark>{expected_suffix}")
        );
        let (prefix, suffix) = result.split_once("<mark>中文</mark>").unwrap();
        assert_eq!(prefix.chars().count(), 40);
        assert_eq!(suffix.chars().count(), 60);
    }

    #[test]
    fn snippet_highlights_and_escapes() {
        let text = "<script> hello world";
        let snippet = snippet(text, "hello");
        assert!(snippet.contains("<mark>hello</mark>"));
        assert!(snippet.contains("&lt;script&gt;"));
    }
}
