//! 认证用例：注册、登录、2FA、刷新令牌、登出、改密码与 TOTP 管理。

use chrono::{Duration, Utc};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter, Set,
    TransactionTrait,
};

use crate::auth;
use crate::config::AppConfig;
use crate::crypto;
use crate::dto::{
    AuthResponse, AuthTokens, ChangePasswordInput, LoginInput, RegisterInput, TwoFactorLoginInput,
    UserDto,
};
use crate::entities::{login_challenge, refresh_token, user};
use crate::error::{AppError, AppResult};
use crate::ids;
use crate::state::AppState;
use crate::validation;

const CHALLENGE_TTL_MINUTES: i64 = 10;

/// 注册新用户并直接签发令牌。
pub async fn register(
    state: &AppState,
    input: RegisterInput,
    user_agent: Option<String>,
) -> AppResult<AuthResponse> {
    let site = crate::service::site::get(state.db()).await?;
    if !site.allow_registration {
        return Err(AppError::Forbidden(
            "站点已关闭公开注册，请联系管理员创建账号".to_owned(),
        ));
    }

    let email = validation::email(&input.email)?;
    validation::password(&input.password)?;
    let name = validation::name(&input.name)?;

    let exists = user::Entity::find()
        .filter(user::Column::Email.eq(&email))
        .one(state.db())
        .await?
        .is_some();
    if exists {
        return Err(AppError::Conflict("该邮箱已注册".to_owned()));
    }

    let now = Utc::now().fixed_offset();
    let password_hash = crypto::hash_password_async(input.password).await?;
    let user_id = ids::next_id();
    let is_site_admin = user::Entity::find()
        .filter(user::Column::IsSiteAdmin.eq(true))
        .count(state.db())
        .await?
        == 0;
    let model = user::ActiveModel {
        id: Set(user_id),
        email: Set(email),
        password_hash: Set(password_hash),
        name: Set(name),
        avatar_url: Set(String::new()),
        totp_secret: Set(None),
        totp_enabled: Set(false),
        is_disabled: Set(false),
        token_version: Set(0),
        is_site_admin: Set(is_site_admin),
        created_at: Set(now),
        updated_at: Set(now),
    }
    .insert(state.db())
    .await?;

    let tokens = issue_tokens(state.db(), &state.config, &model, user_agent.as_deref()).await?;
    Ok(AuthResponse {
        user: UserDto::from_model(&model, true),
        tokens,
    })
}

/// 密码登录；启用 2FA 时返回 `TWO_FACTOR_REQUIRED` 挑战。
pub async fn login(
    state: &AppState,
    input: LoginInput,
    user_agent: Option<String>,
) -> AppResult<AuthResponse> {
    let email = input.email.trim().to_lowercase();
    if email.is_empty() || input.password.is_empty() {
        return Err(AppError::Unauthorized("邮箱或密码不正确".to_owned()));
    }

    let Some(model) = user::Entity::find()
        .filter(user::Column::Email.eq(email))
        .one(state.db())
        .await?
    else {
        return Err(AppError::Unauthorized("邮箱或密码不正确".to_owned()));
    };

    if !crypto::verify_password_async(input.password, model.password_hash.clone()).await? {
        return Err(AppError::Unauthorized("邮箱或密码不正确".to_owned()));
    }
    if model.is_disabled {
        return Err(AppError::AccountDisabled);
    }

    if model.totp_enabled {
        let now = Utc::now().fixed_offset();
        let challenge = login_challenge::ActiveModel {
            id: Set(ids::next_id()),
            user_id: Set(model.id),
            expires_at: Set(now + Duration::minutes(CHALLENGE_TTL_MINUTES)),
            consumed_at: Set(None),
            created_at: Set(now),
        }
        .insert(state.db())
        .await?;
        return Err(AppError::TwoFactorRequired(challenge.id.to_string()));
    }

    let tokens = issue_tokens(state.db(), &state.config, &model, user_agent.as_deref()).await?;
    Ok(AuthResponse {
        user: UserDto::from_model(&model, true),
        tokens,
    })
}

/// 提交 TOTP 验证码换取令牌。
pub async fn login_2fa(
    state: &AppState,
    input: TwoFactorLoginInput,
    user_agent: Option<String>,
) -> AppResult<AuthResponse> {
    let challenge_id = ids::parse_id(&input.challenge_id, "challenge_id")?;
    let now = Utc::now().fixed_offset();
    let challenge = login_challenge::Entity::find_by_id(challenge_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::Unauthorized("验证码不正确或已过期".to_owned()))?;

    if challenge.consumed_at.is_some() || challenge.expires_at < now {
        return Err(AppError::Unauthorized("验证码不正确或已过期".to_owned()));
    }

    let model = user::Entity::find_by_id(challenge.user_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::Unauthorized("验证码不正确或已过期".to_owned()))?;
    if model.is_disabled {
        return Err(AppError::AccountDisabled);
    }
    let secret = model
        .totp_secret
        .as_deref()
        .ok_or_else(|| AppError::Unauthorized("该账号未绑定两步验证".to_owned()))?;
    let secret = crypto::decrypt_secret(secret, &state.config.totp_key)?;
    if !crypto::verify_totp(&secret, &input.code) {
        return Err(AppError::Unauthorized("验证码不正确或已过期".to_owned()));
    }

    // 一次性消费：条件更新避免并发重复使用。
    let updated = login_challenge::Entity::update_many()
        .col_expr(
            login_challenge::Column::ConsumedAt,
            sea_orm::sea_query::Expr::value(now),
        )
        .filter(login_challenge::Column::Id.eq(challenge_id))
        .filter(login_challenge::Column::ConsumedAt.is_null())
        .exec(state.db())
        .await?;
    if updated.rows_affected == 0 {
        return Err(AppError::Unauthorized("验证码不正确或已过期".to_owned()));
    }

    let tokens = issue_tokens(state.db(), &state.config, &model, user_agent.as_deref()).await?;
    Ok(AuthResponse {
        user: UserDto::from_model(&model, true),
        tokens,
    })
}

/// 刷新令牌轮换：吊销旧令牌并签发新令牌对。
pub async fn refresh(
    state: &AppState,
    refresh_token_value: String,
    user_agent: Option<String>,
) -> AppResult<AuthTokens> {
    let token_hash = crypto::sha256_hex(&refresh_token_value);
    let now = Utc::now().fixed_offset();
    let stored = refresh_token::Entity::find()
        .filter(refresh_token::Column::TokenHash.eq(token_hash))
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::Unauthorized("刷新令牌无效，请重新登录".to_owned()))?;

    if stored.revoked_at.is_some() || stored.expires_at < now {
        return Err(AppError::Unauthorized(
            "刷新令牌已失效，请重新登录".to_owned(),
        ));
    }

    let model = user::Entity::find_by_id(stored.user_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::Unauthorized("刷新令牌无效，请重新登录".to_owned()))?;
    if model.is_disabled {
        return Err(AppError::AccountDisabled);
    }

    let txn = state.db().begin().await?;
    refresh_token::Entity::update_many()
        .col_expr(
            refresh_token::Column::RevokedAt,
            sea_orm::sea_query::Expr::value(now),
        )
        .filter(refresh_token::Column::Id.eq(stored.id))
        .filter(refresh_token::Column::RevokedAt.is_null())
        .exec(&txn)
        .await?;
    let tokens = issue_tokens(&txn, &state.config, &model, user_agent.as_deref()).await?;
    txn.commit().await?;
    Ok(tokens)
}

/// 登出：吊销该用户全部刷新令牌。
pub async fn logout(state: &AppState, user_id: i64) -> AppResult<()> {
    let now = Utc::now().fixed_offset();
    refresh_token::Entity::update_many()
        .col_expr(
            refresh_token::Column::RevokedAt,
            sea_orm::sea_query::Expr::value(now),
        )
        .filter(refresh_token::Column::UserId.eq(user_id))
        .filter(refresh_token::Column::RevokedAt.is_null())
        .exec(state.db())
        .await?;
    Ok(())
}

/// 当前用户信息。
pub async fn me(state: &AppState, user_id: i64) -> AppResult<UserDto> {
    let model = user::Entity::find_by_id(user_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("用户不存在".to_owned()))?;
    Ok(UserDto::from_model(&model, true))
}

/// 修改密码：校验旧密码，更新散列与 token_version，并吊销全部刷新令牌。
pub async fn change_password(
    state: &AppState,
    user_id: i64,
    input: ChangePasswordInput,
) -> AppResult<()> {
    validation::password(&input.new_password)?;
    let model = user::Entity::find_by_id(user_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("用户不存在".to_owned()))?;

    if !crypto::verify_password_async(input.old_password.clone(), model.password_hash.clone())
        .await?
    {
        return Err(AppError::Validation(vec![crate::error::FieldError::new(
            "old_password",
            "旧密码不正确",
        )]));
    }
    if input.old_password == input.new_password {
        return Err(AppError::Validation(vec![crate::error::FieldError::new(
            "new_password",
            "新密码不能与旧密码相同",
        )]));
    }

    let password_hash = crypto::hash_password_async(input.new_password).await?;
    let now = Utc::now().fixed_offset();
    let new_token_version = model.token_version + 1;
    let txn = state.db().begin().await?;
    let mut active: user::ActiveModel = model.into();
    active.password_hash = Set(password_hash);
    active.token_version = Set(new_token_version);
    active.updated_at = Set(now);
    active.update(&txn).await?;

    refresh_token::Entity::update_many()
        .col_expr(
            refresh_token::Column::RevokedAt,
            sea_orm::sea_query::Expr::value(now),
        )
        .filter(refresh_token::Column::UserId.eq(user_id))
        .filter(refresh_token::Column::RevokedAt.is_null())
        .exec(&txn)
        .await?;
    txn.commit().await?;
    Ok(())
}

/// 开始绑定 TOTP：生成密钥但暂不启用。
pub async fn totp_setup(
    state: &AppState,
    user_id: i64,
    pasted_secret: Option<String>,
) -> AppResult<(String, String)> {
    let model = user::Entity::find_by_id(user_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("用户不存在".to_owned()))?;
    if model.totp_enabled {
        return Err(AppError::Conflict(
            "两步验证已启用，请先解绑再重新绑定".to_owned(),
        ));
    }

    let secret = match pasted_secret
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(value) => crypto::normalize_totp_secret(value).ok_or_else(|| {
            crate::validation::invalid("secret", "密钥格式不正确，应为 Base32 字符串")
        })?,
        None => crypto::generate_totp_secret(),
    };
    let encrypted = crypto::encrypt_secret(&secret, &state.config.totp_key)?;
    let mut active: user::ActiveModel = model.clone().into();
    active.totp_secret = Set(Some(encrypted));
    active.totp_enabled = Set(false);
    active.updated_at = Set(Utc::now().fixed_offset());
    active.update(state.db()).await?;

    Ok((secret.clone(), crypto::totp_url(&secret, &model.email)))
}

/// 启用 TOTP：校验一次验证码后置为启用。
pub async fn totp_enable(state: &AppState, user_id: i64, code: &str) -> AppResult<()> {
    let model = user::Entity::find_by_id(user_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("用户不存在".to_owned()))?;
    let secret = model
        .totp_secret
        .as_deref()
        .ok_or_else(|| AppError::Conflict("请先调用 TOTP 绑定接口".to_owned()))?;
    let secret = crypto::decrypt_secret(secret, &state.config.totp_key)?;
    if !crypto::verify_totp(&secret, code) {
        return Err(AppError::Validation(vec![crate::error::FieldError::new(
            "code",
            "验证码不正确",
        )]));
    }

    let mut active: user::ActiveModel = model.into();
    active.totp_enabled = Set(true);
    active.updated_at = Set(Utc::now().fixed_offset());
    active.update(state.db()).await?;
    Ok(())
}

/// 解绑 TOTP：校验验证码后清空密钥并关闭 2FA。
pub async fn totp_disable(state: &AppState, user_id: i64, code: &str) -> AppResult<()> {
    let model = user::Entity::find_by_id(user_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("用户不存在".to_owned()))?;
    if !model.totp_enabled {
        return Err(AppError::Conflict("两步验证未启用".to_owned()));
    }
    let secret = model
        .totp_secret
        .as_deref()
        .ok_or_else(|| AppError::Conflict("两步验证未启用".to_owned()))?;
    let secret = crypto::decrypt_secret(secret, &state.config.totp_key)?;
    if !crypto::verify_totp(&secret, code) {
        return Err(AppError::Validation(vec![crate::error::FieldError::new(
            "code",
            "验证码不正确",
        )]));
    }

    let mut active: user::ActiveModel = model.into();
    active.totp_secret = Set(None);
    active.totp_enabled = Set(false);
    active.updated_at = Set(Utc::now().fixed_offset());
    active.update(state.db()).await?;
    Ok(())
}

/// 更新个人资料。
pub async fn update_profile(
    state: &AppState,
    user_id: i64,
    input: crate::dto::UpdateUserInput,
) -> AppResult<UserDto> {
    let model = user::Entity::find_by_id(user_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("用户不存在".to_owned()))?;

    let name = match input.name {
        Some(name) => Some(validation::name(&name)?),
        None => None,
    };
    let avatar_url = match input.avatar_url {
        Some(url) => Some(validation::avatar_url(&url)?),
        None => None,
    };

    let mut active: user::ActiveModel = model.into();
    if let Some(name) = name {
        active.name = Set(name);
    }
    if let Some(url) = avatar_url {
        active.avatar_url = Set(url);
    }
    active.updated_at = Set(Utc::now().fixed_offset());
    let updated = active.update(state.db()).await?;
    Ok(UserDto::from_model(&updated, true))
}

/// 读取用户并校验存在。
pub async fn user_by_id(state: &AppState, user_id: i64) -> AppResult<user::Model> {
    user::Entity::find_by_id(user_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("用户不存在".to_owned()))
}

/// 生成令牌对并写入刷新令牌。
async fn issue_tokens<C: ConnectionTrait>(
    db: &C,
    config: &AppConfig,
    model: &user::Model,
    user_agent: Option<&str>,
) -> AppResult<AuthTokens> {
    let access_token = auth::issue_access_token(config, model.id, model.token_version)?;
    let refresh_token_value = crypto::random_hex(32);
    let now = Utc::now().fixed_offset();
    refresh_token::ActiveModel {
        id: Set(ids::next_id()),
        user_id: Set(model.id),
        token_hash: Set(crypto::sha256_hex(&refresh_token_value)),
        user_agent: Set(user_agent.map(|value| value.chars().take(255).collect())),
        expires_at: Set(now + Duration::days(config.refresh_token_ttl_days)),
        revoked_at: Set(None),
        created_at: Set(now),
    }
    .insert(db)
    .await?;

    Ok(AuthTokens {
        access_token,
        refresh_token: refresh_token_value,
        token_type: "Bearer",
        expires_in: config.access_token_ttl_secs,
    })
}
