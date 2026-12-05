//! 输入校验：不依赖额外框架，错误统一收集为字段级 [`FieldError`]。
//!
//! 所有校验在 service 层执行，数据库长度约束只作为最后一道防线。

use crate::dto::SpaceRole;
use crate::error::{AppError, AppResult, FieldError};

/// 校验并归一化邮箱（统一小写、去首尾空白）。
pub fn email(value: &str) -> AppResult<String> {
    let email = value.trim().to_lowercase();
    if email.is_empty() {
        return Err(invalid("email", "邮箱不能为空"));
    }
    if email.len() > 255 {
        return Err(invalid("email", "邮箱长度不能超过 255 个字符"));
    }
    let mut parts = email.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        return Err(invalid("email", "邮箱格式不正确"));
    };
    if local.is_empty()
        || domain.is_empty()
        || !domain.contains('.')
        || email.chars().any(char::is_whitespace)
    {
        return Err(invalid("email", "邮箱格式不正确"));
    }
    Ok(email)
}

/// 校验密码：至少 8 位，包含字母与数字，最长 128 位。
pub fn password(value: &str) -> AppResult<()> {
    if value.chars().count() < 8 {
        return Err(invalid("password", "密码至少 8 位"));
    }
    if value.chars().count() > 128 {
        return Err(invalid("password", "密码不能超过 128 位"));
    }
    let has_letter = value.chars().any(char::is_alphabetic);
    let has_digit = value.chars().any(|ch| ch.is_ascii_digit());
    if !has_letter || !has_digit {
        return Err(invalid("password", "密码必须同时包含字母与数字"));
    }
    Ok(())
}

/// 校验昵称：2～32 个字符。
pub fn name(value: &str) -> AppResult<String> {
    let name = value.trim();
    let len = name.chars().count();
    if !(2..=32).contains(&len) {
        return Err(invalid("name", "昵称长度需为 2～32 个字符"));
    }
    Ok(name.to_owned())
}

/// 校验空间名称：1～128 个字符。
pub fn space_name(value: &str) -> AppResult<String> {
    let name = value.trim();
    if name.is_empty() || name.chars().count() > 128 {
        return Err(invalid("name", "空间名称需为 1～128 个字符"));
    }
    Ok(name.to_owned())
}

/// 校验空间描述：不超过 1024 个字符。
pub fn space_description(value: &str) -> AppResult<String> {
    if value.chars().count() > 1024 {
        return Err(invalid("description", "空间描述不能超过 1024 个字符"));
    }
    Ok(value.trim().to_owned())
}

/// 校验文档标题：1～255 个字符。
pub fn document_title(value: &str) -> AppResult<String> {
    let title = value.trim();
    if title.is_empty() || title.chars().count() > 255 {
        return Err(invalid("title", "文档标题需为 1～255 个字符"));
    }
    Ok(title.to_owned())
}

/// 校验评论内容：非空且不超过 10000 个字符。
pub fn comment_body(value: &str) -> AppResult<String> {
    let body = value.trim();
    if body.is_empty() || body.chars().count() > 10_000 {
        return Err(invalid("body", "评论内容需为 1～10000 个字符"));
    }
    Ok(body.to_owned())
}

/// 校验图片 / 文件地址长度。
pub fn avatar_url(value: &str) -> AppResult<String> {
    let value = value.trim();
    if value.chars().count() > 512 {
        return Err(invalid("avatar_url", "头像地址不能超过 512 个字符"));
    }
    Ok(value.to_owned())
}

/// 解析可邀请的成员角色（不能通过邀请直接产生 OWNER）。
pub fn member_role(value: &str) -> AppResult<SpaceRole> {
    match SpaceRole::parse(value.trim()) {
        Some(role @ (SpaceRole::Admin | SpaceRole::Editor | SpaceRole::Viewer)) => Ok(role),
        Some(SpaceRole::Owner) => Err(invalid("role", "不能通过该接口授予 OWNER 角色")),
        None => Err(invalid("role", "角色必须是 ADMIN / EDITOR / VIEWER")),
    }
}

/// 把多个字段错误合并成一次响应。
pub fn collect(errors: Vec<Option<FieldError>>) -> AppResult<()> {
    let errors: Vec<FieldError> = errors.into_iter().flatten().collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(AppError::Validation(errors))
    }
}

/// 构造字段级错误。
pub fn invalid(field: &'static str, message: &'static str) -> AppError {
    AppError::Validation(vec![FieldError::new(field, message)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_is_normalized() {
        assert_eq!(email("  Alice@Example.COM ").unwrap(), "alice@example.com");
        assert!(email("not-an-email").is_err());
    }

    #[test]
    fn password_requires_letter_and_digit() {
        assert!(password("Passw0rd").is_ok());
        assert!(password("password").is_err());
        assert!(password("12345678").is_err());
        assert!(password("Pw0").is_err());
    }

    #[test]
    fn member_role_rejects_owner() {
        assert!(member_role("EDITOR").is_ok());
        assert!(member_role("OWNER").is_err());
        assert!(member_role("GUEST").is_err());
    }
}
