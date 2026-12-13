//! 密码、令牌与 TOTP 相关的密码学工具。
//!
//! - 密码：argon2 加盐散列；
//! - 刷新令牌：随机 256 位，数据库只存 SHA-256；
//! - TOTP：RFC 6238（HMAC-SHA1、6 位、30 秒），密钥用 AES-256-GCM 加密后入库。

use aes_gcm::aead::Aead;
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Argon2, password_hash::rand_core::OsRng as ArgonOsRng};
use base32::Alphabet;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use hmac::{Hmac, Mac};
use rand::RngCore;
use rand::rngs::OsRng;
use sha1::Sha1;
use sha2::{Digest, Sha256};

use crate::error::{AppError, AppResult};

type HmacSha1 = Hmac<Sha1>;

/// TOTP 允许的时间窗（当前时间片前后各 1 个，容忍客户端时钟偏差）。
const TOTP_WINDOW: i64 = 2;

/// 使用 argon2 生成密码散列。
pub fn hash_password(password: &str) -> AppResult<String> {
    let salt = SaltString::generate(&mut ArgonOsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|error| AppError::Internal(anyhow::anyhow!("密码散列失败: {error}")))
}

pub async fn hash_password_async(password: String) -> AppResult<String> {
    tokio::task::spawn_blocking(move || hash_password(&password))
        .await
        .map_err(|error| AppError::Internal(error.into()))?
}

/// 校验明文密码与 argon2 散列。
pub fn verify_password(password: &str, hash: &str) -> AppResult<bool> {
    let parsed = PasswordHash::new(hash)
        .map_err(|error| AppError::Internal(anyhow::anyhow!("密码散列格式非法: {error}")))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

pub async fn verify_password_async(password: String, hash: String) -> AppResult<bool> {
    tokio::task::spawn_blocking(move || verify_password(&password, &hash))
        .await
        .map_err(|error| AppError::Internal(error.into()))?
}

/// 计算 SHA-256 十六进制摘要（刷新令牌入库前使用）。
pub fn sha256_hex(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}

/// 生成 `n` 字节随机数的十六进制字符串。
pub fn random_hex(n: usize) -> String {
    let mut bytes = vec![0_u8; n];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// 生成满足「至少 8 位、含字母与数字」规则的临时密码。
pub fn random_password() -> String {
    format!("Kb{}!{}", random_hex(4), random_hex(4))
}

/// 生成 TOTP 密钥：20 字节随机数，base32（无 padding）编码。
pub fn generate_totp_secret() -> String {
    let mut bytes = [0_u8; 20];
    OsRng.fill_bytes(&mut bytes);
    base32::encode(Alphabet::Rfc4648 { padding: false }, &bytes)
}

/// 生成 `otpauth://` 链接，供客户端扫码。
pub fn totp_url(secret: &str, account: &str) -> String {
    let account = format!("KnowledgeBase:{account}");
    let label = urlencoding::encode(&account);
    format!(
        "otpauth://totp/{label}?secret={secret}&issuer=KnowledgeBase&algorithm=SHA1&digits=6&period=30"
    )
}

/// 规范化用户粘贴的 TOTP 密钥：去掉空格 / 连字符并转大写。
pub fn normalize_totp_secret(value: &str) -> Option<String> {
    let normalized: String = value
        .chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '-')
        .collect::<String>()
        .to_ascii_uppercase();
    if normalized.len() < 16 {
        return None;
    }
    base32::decode(Alphabet::Rfc4648 { padding: false }, &normalized)?;
    Some(normalized)
}

/// 校验 TOTP 验证码（允许前后各两个时间片，容忍设备时钟偏差）。
pub fn verify_totp(secret: &str, code: &str) -> bool {
    let code: String = code.chars().filter(char::is_ascii_digit).collect();
    if code.len() != 6 {
        return false;
    }
    let Some(secret) = normalize_totp_secret(secret) else {
        return false;
    };
    let Some(key) = base32::decode(Alphabet::Rfc4648 { padding: false }, &secret) else {
        return false;
    };
    let counter = current_totp_counter();
    for offset in -TOTP_WINDOW..=TOTP_WINDOW {
        let expected = totp_code(&key, counter + offset);
        if constant_time_eq(expected.as_bytes(), code.as_bytes()) {
            return true;
        }
    }
    false
}

/// 用配置口令派生 AES-256 密钥并加密 TOTP 密钥。
pub fn encrypt_secret(plaintext: &str, key_material: &str) -> AppResult<String> {
    let cipher = cipher_from_key(key_material)?;
    let mut nonce = [0_u8; 12];
    OsRng.fill_bytes(&mut nonce);
    let ciphertext = cipher
        .encrypt(&Nonce::from(nonce), plaintext.as_bytes())
        .map_err(|_| AppError::Internal(anyhow::anyhow!("TOTP 密钥加密失败")))?;
    let mut combined = Vec::with_capacity(nonce.len() + ciphertext.len());
    combined.extend_from_slice(&nonce);
    combined.extend_from_slice(&ciphertext);
    Ok(format!("v1:{}", BASE64.encode(combined)))
}

/// 解密 TOTP 密钥；兼容历史上可能直接存储的明文。
pub fn decrypt_secret(ciphertext: &str, key_material: &str) -> AppResult<String> {
    let Some(encoded) = ciphertext.strip_prefix("v1:") else {
        return Ok(ciphertext.to_owned());
    };
    let combined = BASE64
        .decode(encoded)
        .map_err(|error| AppError::Internal(anyhow::anyhow!("TOTP 密钥解码失败: {error}")))?;
    if combined.len() < 13 {
        return Err(AppError::Internal(anyhow::anyhow!("TOTP 密钥长度非法")));
    }
    let (nonce, body) = combined.split_at(12);
    let nonce: [u8; 12] = nonce
        .try_into()
        .map_err(|_| AppError::Internal(anyhow::anyhow!("TOTP 密钥 nonce 长度非法")))?;
    let cipher = cipher_from_key(key_material)?;
    let plaintext = cipher
        .decrypt(&Nonce::from(nonce), body)
        .map_err(|_| AppError::Internal(anyhow::anyhow!("TOTP 密钥解密失败")))?;
    String::from_utf8(plaintext)
        .map_err(|error| AppError::Internal(anyhow::anyhow!("TOTP 密钥不是 UTF-8: {error}")))
}

fn cipher_from_key(key_material: &str) -> AppResult<Aes256Gcm> {
    let key = Sha256::digest(key_material.as_bytes());
    Aes256Gcm::new_from_slice(&key)
        .map_err(|error| AppError::Internal(anyhow::anyhow!("AES 密钥初始化失败: {error}")))
}

fn current_totp_counter() -> i64 {
    chrono::Utc::now().timestamp() / 30
}

fn totp_code(key: &[u8], counter: i64) -> String {
    let mut mac = <HmacSha1 as Mac>::new_from_slice(key).expect("HMAC 支持任意长度密钥");
    mac.update(&counter.to_be_bytes());
    let digest = mac.finalize().into_bytes();
    let offset = (digest[19] & 0x0f) as usize;
    let binary = ((digest[offset] & 0x7f) as u32) << 24
        | (digest[offset + 1] as u32) << 16
        | (digest[offset + 2] as u32) << 8
        | digest[offset + 3] as u32;
    format!("{:06}", binary % 1_000_000)
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0_u8;
    for (a, b) in left.iter().zip(right) {
        difference |= a ^ b;
    }
    difference == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_hash_roundtrip() {
        let hash = hash_password("Passw0rd!").unwrap();
        assert!(verify_password("Passw0rd!", &hash).unwrap());
        assert!(!verify_password("wrong", &hash).unwrap());
    }

    #[test]
    fn totp_secret_can_be_verified() {
        let secret = generate_totp_secret();
        let key = base32::decode(Alphabet::Rfc4648 { padding: false }, &secret).unwrap();
        let code = totp_code(&key, current_totp_counter());
        assert!(verify_totp(&secret, &code));
        assert!(!verify_totp(&secret, "000000"));
    }

    #[test]
    fn totp_secret_encryption_roundtrip() {
        let secret = generate_totp_secret();
        let encrypted = encrypt_secret(&secret, "test-key").unwrap();
        assert_ne!(secret, encrypted);
        assert_eq!(decrypt_secret(&encrypted, "test-key").unwrap(), secret);
    }

    #[test]
    fn sha256_is_stable() {
        assert_eq!(
            sha256_hex("hello"),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }
}
