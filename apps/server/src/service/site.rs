//! 站点身份配置：站点名称、Logo、描述、创建者与页脚。
//!
//! 单例表 `site_settings(id = 1)`；只有 `users.is_site_admin = true` 的用户可以修改。
//! 首个注册用户会自动成为站点管理员。

use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, Set,
};

use crate::dto::{SiteSettingsDto, UpdateSiteSettingsInput};
use crate::entities::{site_settings, user};
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::validation;

const SITE_ID: i32 = 1;

fn default_settings() -> site_settings::ActiveModel {
    site_settings::ActiveModel {
        id: Set(SITE_ID),
        site_name: Set("天穹 KnowledgeBase".to_owned()),
        site_short_name: Set("天穹".to_owned()),
        site_subtitle: Set("开源协会知识库".to_owned()),
        site_description: Set(
            "天津科技大学开放原子开源协会的类语雀知识库：空间、文档、版本、评论、搜索与实时协作。"
                .to_owned(),
        ),
        logo_url: Set("/icon/favicon.svg".to_owned()),
        creator_name: Set("天津科技大学开放原子开源协会".to_owned()),
        creator_url: Set("https://github.com/TUST-Open-Source-Club".to_owned()),
        footer_text: Set("知识在连接中持续生长".to_owned()),
        contact_email: Set(String::new()),
        allow_registration: Set(true),
        updated_at: Set(Utc::now().fixed_offset()),
    }
}

/// 读取站点配置；缺少时补默认行。
pub async fn get(db: &DatabaseConnection) -> AppResult<SiteSettingsDto> {
    let model = match site_settings::Entity::find_by_id(SITE_ID).one(db).await? {
        Some(model) => model,
        None => default_settings().insert(db).await?,
    };
    Ok(SiteSettingsDto::from(&model))
}

/// 更新站点配置（站点管理员）。
pub async fn update(
    state: &AppState,
    user_id: i64,
    input: UpdateSiteSettingsInput,
) -> AppResult<SiteSettingsDto> {
    ensure_site_admin(state, user_id).await?;
    let current = match site_settings::Entity::find_by_id(SITE_ID)
        .one(state.db())
        .await?
    {
        Some(current) => current,
        None => default_settings().insert(state.db()).await?,
    };

    let site_name = match input.site_name {
        Some(value) => Some(required(&value, "site_name", 128)?),
        None => None,
    };
    let site_short_name = match input.site_short_name {
        Some(value) => Some(required(&value, "site_short_name", 64)?),
        None => None,
    };
    let site_subtitle = match input.site_subtitle {
        Some(value) => Some(optional(&value, "site_subtitle", 128)?),
        None => None,
    };
    let site_description = match input.site_description {
        Some(value) => Some(optional(&value, "site_description", 512)?),
        None => None,
    };
    let logo_url = match input.logo_url {
        Some(value) => Some(optional(&value, "logo_url", 512)?),
        None => None,
    };
    let creator_name = match input.creator_name {
        Some(value) => Some(required(&value, "creator_name", 255)?),
        None => None,
    };
    let creator_url = match input.creator_url {
        Some(value) => Some(optional(&value, "creator_url", 512)?),
        None => None,
    };
    let footer_text = match input.footer_text {
        Some(value) => Some(optional(&value, "footer_text", 255)?),
        None => None,
    };
    let allow_registration = input.allow_registration;
    let contact_email = match input.contact_email {
        Some(value) => {
            let value = value.trim().to_owned();
            if !value.is_empty() {
                validation::email(&value)?;
            }
            Some(value)
        }
        None => None,
    };

    let mut active: site_settings::ActiveModel = current.into();
    if let Some(value) = site_name {
        active.site_name = Set(value);
    }
    if let Some(value) = site_short_name {
        active.site_short_name = Set(value);
    }
    if let Some(value) = site_subtitle {
        active.site_subtitle = Set(value);
    }
    if let Some(value) = site_description {
        active.site_description = Set(value);
    }
    if let Some(value) = logo_url {
        active.logo_url = Set(value);
    }
    if let Some(value) = creator_name {
        active.creator_name = Set(value);
    }
    if let Some(value) = creator_url {
        active.creator_url = Set(value);
    }
    if let Some(value) = footer_text {
        active.footer_text = Set(value);
    }
    if let Some(value) = contact_email {
        active.contact_email = Set(value);
    }
    if let Some(value) = allow_registration {
        active.allow_registration = Set(value);
    }
    active.updated_at = Set(Utc::now().fixed_offset());
    let updated = active.update(state.db()).await?;
    Ok(SiteSettingsDto::from(&updated))
}

/// 首个注册用户自动成为站点管理员；老库启动时补齐。
pub async fn ensure_admin(db: &DatabaseConnection) -> AppResult<()> {
    let admins = user::Entity::find()
        .filter(user::Column::IsSiteAdmin.eq(true))
        .count(db)
        .await?;
    if admins > 0 {
        return Ok(());
    }
    let first = user::Entity::find()
        .order_by_asc(user::Column::CreatedAt)
        .order_by_asc(user::Column::Id)
        .one(db)
        .await?;
    if let Some(first) = first {
        let mut active: user::ActiveModel = first.into();
        active.is_site_admin = Set(true);
        active.update(db).await?;
        tracing::info!("promoted first user to site admin");
    }
    Ok(())
}

pub async fn ensure_site_admin(state: &AppState, user_id: i64) -> AppResult<()> {
    let model = user::Entity::find_by_id(user_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("用户不存在".to_owned()))?;
    if !model.is_site_admin {
        return Err(AppError::Forbidden(
            "只有站点管理员可以修改站点身份".to_owned(),
        ));
    }
    Ok(())
}

fn required(value: &str, field: &'static str, max: usize) -> AppResult<String> {
    let value = value.trim();
    if value.is_empty() {
        return Err(validation::invalid(field, "不能为空"));
    }
    if value.chars().count() > max {
        return Err(AppError::Validation(vec![crate::error::FieldError::new(
            field,
            format!("长度不能超过 {max} 个字符"),
        )]));
    }
    Ok(value.to_owned())
}

fn optional(value: &str, field: &'static str, max: usize) -> AppResult<String> {
    let value = value.trim();
    if value.chars().count() > max {
        return Err(AppError::Validation(vec![crate::error::FieldError::new(
            field,
            format!("长度不能超过 {max} 个字符"),
        )]));
    }
    Ok(value.to_owned())
}
