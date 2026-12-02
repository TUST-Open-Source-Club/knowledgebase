//! 邮箱和密码的纯函数校验

/// 邮箱的纯函数校验
///
/// 按 空白、长度、'@'、本地部分、域名 顺序检查。
/// # 示例
///
/// ~~~
/// use knowledgebase_server::utils::validation::validate_email;
///
/// assert!(validate_email("a@b.c").is_ok());
/// assert!(validate_email("not-an-email").is_err());
/// ~~~
pub fn validate_email(input: &str) -> Result<(), String> {
    if input.chars().any(char::is_whitespace) {
        return Err("邮箱不能包含空白字符".to_owned());
    }

    let len = input.chars().count();
    if !(3..=255).contains(&len) {
        return Err("邮箱长度必须在 3-255 之间".to_owned());
    }

    let Some((local, domain)) = input.split_once('@') else {
        return Err("邮箱必须包含 '@'".to_owned());
    };
    if domain.contains('@') {
        return Err("邮箱必须包含且只包含一个 @ ".to_owned());
    }
    if local.is_empty() {
        return Err("邮箱本地部分不能为空".to_owned());
    }
    if !domain.contains('.') || domain.starts_with('.') || domain.ends_with('.') {
        return Err("邮箱名必须包含 ‘.’,不能以 ‘.’ 开头或结尾".to_owned());
    }

    Ok(())
}

/// 密码的纯函数校验
///
/// 按 长度、字母、数字、空白 顺序检查。
///
/// # 示例
///
/// ~~~
/// use knowledgebase_server::utils::validation::validate_password;
///
/// assert!(validate_password("abc12345").is_ok());
/// assert!(validate_password("abcdefgh").is_err());
/// ~~~
pub fn validate_password(input: &str) -> Result<(), String> {
    let len = input.chars().count();
    if !(8..=64).contains(&len) {
        return Err("密码长度必须在 8-64 之间".to_owned());
    }
    if input.chars().any(char::is_whitespace) {
        return Err("密码不能包含空白字符".to_owned());
    }
    if !input.chars().any(|c| c.is_ascii_alphabetic()) {
        return Err("密码必须包含字母".to_owned());
    }
    if !input.chars().any(|c| c.is_ascii_digit()) {
        return Err("密码必须包含数字".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    /// 合法邮箱样例
    fn email_ok_test() {
        assert_eq!(validate_email("test@example.com"), Ok(()));
    }

    #[test]
    /// 非法邮箱样例
    fn email_err_test() {
        let in_boundary = format!("a@{}{}.c", "b".repeat(251), "");
        let out_boundary = format!("a@{}{}.c", "b".repeat(252), "");
        assert_eq!(in_boundary.chars().count(), 255);
        assert_eq!(out_boundary.chars().count(), 256);

        let cases = [
            ("a@b.c", None),
            ("test@example.com", None),
            ("te.s=t@e+xam.ple.com", None),
            ("测@试.域名", None),
            (in_boundary.as_str(), None),
            ("", Some("邮箱长度必须在 3-255 之间")),
            (out_boundary.as_str(), Some("邮箱长度必须在 3-255 之间")),
            ("test-example.com", Some("邮箱必须包含 '@'")),
            ("test@exa@mple.com", Some("邮箱必须包含且只包含一个 @ ")),
            ("@b.c", Some("邮箱本地部分不能为空")),
            (
                "test@examplecom",
                Some("邮箱名必须包含 ‘.’,不能以 ‘.’ 开头或结尾"),
            ),
            (
                "test@examplecom.",
                Some("邮箱名必须包含 ‘.’,不能以 ‘.’ 开头或结尾"),
            ),
            ("test @ example.com ", Some("邮箱不能包含空白字符")),
            ("test@example.com\n", Some("邮箱不能包含空白字符")),
        ];

        for (input, expected) in cases {
            assert_eq!(
                validate_email(input).err().as_deref(),
                expected,
                "input={input:?}"
            );
        }
    }

    #[test]
    fn password_err_test() {
        let in_boundary = "a1".repeat(32);
        let mut out_boundary = in_boundary.clone();
        out_boundary.push('a');
        assert_eq!(in_boundary.chars().count(), 64);
        assert_eq!(out_boundary.chars().count(), 65);

        let cases = [
            ("abc12345", None),
            ("Password-123!", None),
            (in_boundary.as_str(), None),
            ("abc123", Some("密码长度必须在 8-64 之间")),
            (out_boundary.as_str(), Some("密码长度必须在 8-64 之间")),
            ("12345678", Some("密码必须包含字母")),
            ("Passwordabc", Some("密码必须包含数字")),
            ("Password 123", Some("密码不能包含空白字符")),
            ("Password\n123", Some("密码不能包含空白字符")),
        ];

        for (input, expected) in cases {
            assert_eq!(
                validate_password(input).err().as_deref(),
                expected,
                "input={input:?}"
            );
        }
    }
}
