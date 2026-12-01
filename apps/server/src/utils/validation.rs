//! 邮箱和密码的纯函数校验

/// 邮箱的纯函数校验
/// 
/// 按 空白、长度、'@'、本地部分、域名 顺序检查。

pub fn validate_email(input: &str) -> Result<(), String> {
    if input.chars().any(char::is_whitespace) {
        return Err("邮箱不能包含空白字符".to_owned());
    }

    let len = input.chars().count();
    if len < 3 || len > 254 {
        return Err("邮箱长度必须在 3-254 之间".to_owned());
    }

    let Some((local, domain)) = input.split_once('@') 
    else {
        return Err("邮箱必须包含 '@'".to_owned());
    };
    if domain.contains('@') {
        return Err("邮箱必须包含且只包含一个 @ ".to_owned());
    }
    if local.is_empty(){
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
pub fn validate_password(input: &str) -> Result<(), String> {
    if input.chars().count() < 8 || input.chars().count() > 64 {
        return Err("密码长度必须在 8-128 之间".to_owned());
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
    fn email_ok_test(){
        assert_eq!(validate_email("test@example.com"), Ok(()));
    }

    #[test]
    /// 非法邮箱样例
    fn email_err_test(){
        assert_eq!(
            validate_email("a @b.c")
            .unwrap_err(),"邮箱不能包含空白字符"
        );

        assert_eq!(
            validate_email("ab")
            .unwrap_err(),"邮箱长度必须在 3-254 之间"
        );

        assert_eq!(
            validate_email("abc")
            .unwrap_err(),"邮箱必须包含 '@'".to_owned()
        );

        assert_eq!(
            validate_email("a@b@c.com")
            .unwrap_err(),"邮箱必须包含且只包含一个 @ ".to_owned()
        );

        assert_eq!(
            validate_email("@b.c")
            .unwrap_err(),"邮箱本地部分不能为空".to_owned()
        );

        assert_eq!(
            validate_email("a@bc")
            .unwrap_err(),"邮箱名必须包含 ‘.’,不能以 ‘.’ 开头或结尾".to_owned()
        );
    }


    #[test]
    /// 合法密码样例
    fn password_ok_test(){
        assert_eq!(validate_password("Password123"), Ok(()));
    }

    #[test]
    /// 非法密码样例
    fn password_err_test(){
        assert_eq!(
            validate_password("pass123")
            .unwrap_err(),"密码长度必须在 8-128 之间"
        );

        assert_eq!(
            validate_password("Password 123")
            .unwrap_err(),"密码不能包含空白字符"
        );

        assert_eq!(
            validate_password("12345678")
            .unwrap_err(),"密码必须包含字母"
        );

        assert_eq!(
            validate_password("Passwordabc")
            .unwrap_err(),"密码必须包含数字"
        );
        
    }
}
