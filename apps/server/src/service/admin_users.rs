//! 站点账号管理：列表、手工创建、禁用/启用、站点管理员授权、重置密码与 Excel 导入。
//!
//! 所有接口仅站点管理员可用；公开注册关闭后，账号只能通过本模块创建。

use std::io::Cursor;

use calamine::{Data, DataType, Reader, open_workbook_auto_from_rs};
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder,
    Set, TransactionTrait,
};

use crate::crypto;
use crate::dto::{
    AdminCreateUserInput, AdminUpdateUserInput, AdminUserDto, AdminUserQuery, CreatedUserDto,
    ImportErrorDto, ImportUsersResult, PageResult, ResetPasswordDto, TemporaryPasswordDto,
};
use crate::entities::{refresh_token, user};
use crate::error::{AppError, AppResult};
use crate::ids;
use crate::service::site;
use crate::state::AppState;
use crate::validation;

/// 分页查询用户。
pub async fn list(
    state: &AppState,
    actor_id: i64,
    query: &AdminUserQuery,
) -> AppResult<PageResult<AdminUserDto>> {
    site::ensure_site_admin(state, actor_id).await?;
    let page_query = query.page_query();
    let mut selector = user::Entity::find();
    if let Some(keyword) = query.q.as_deref().filter(|value| !value.trim().is_empty()) {
        let pattern = format!("%{}%", keyword.trim());
        selector = selector.filter(
            Condition::any()
                .add(user::Column::Email.like(pattern.clone()))
                .add(user::Column::Name.like(pattern)),
        );
    }
    let paginator = selector
        .order_by_desc(user::Column::CreatedAt)
        .paginate(state.db(), u64::from(page_query.page_size()));
    let total = paginator.num_items().await? as i64;
    let rows = paginator
        .fetch_page(u64::from(page_query.page().saturating_sub(1)))
        .await?;
    Ok(PageResult::new(
        total,
        &page_query,
        rows.iter().map(AdminUserDto::from).collect(),
    ))
}

/// 手工创建账号。
pub async fn create(
    state: &AppState,
    actor_id: i64,
    input: AdminCreateUserInput,
) -> AppResult<CreatedUserDto> {
    site::ensure_site_admin(state, actor_id).await?;
    create_user(
        state,
        &input.email,
        &input.name,
        input.password.as_deref(),
        input.is_site_admin.unwrap_or(false),
    )
    .await
}

/// 更新账号状态 / 昵称 / 站点管理员身份。
pub async fn update(
    state: &AppState,
    actor_id: i64,
    target_id: i64,
    input: AdminUpdateUserInput,
) -> AppResult<AdminUserDto> {
    site::ensure_site_admin(state, actor_id).await?;
    let target = user::Entity::find_by_id(target_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("用户不存在".to_owned()))?;

    if target_id == actor_id && input.is_disabled == Some(true) {
        return Err(validation::invalid("is_disabled", "不能禁用当前登录账号"));
    }
    if target_id == actor_id && input.is_site_admin == Some(false) {
        return Err(validation::invalid(
            "is_site_admin",
            "不能取消自己的站点管理员身份",
        ));
    }
    let removing_admin = target.is_site_admin
        && (input.is_site_admin == Some(false) || input.is_disabled == Some(true));
    if removing_admin {
        let admins = user::Entity::find()
            .filter(user::Column::IsSiteAdmin.eq(true))
            .filter(user::Column::IsDisabled.eq(false))
            .count(state.db())
            .await?;
        if admins <= 1 {
            return Err(AppError::Conflict(
                "至少需要保留一个可用的站点管理员".to_owned(),
            ));
        }
    }

    let name = match input.name {
        Some(value) => Some(validation::name(&value)?),
        None => None,
    };

    let mut active: user::ActiveModel = target.into();
    if let Some(value) = name {
        active.name = Set(value);
    }
    if let Some(value) = input.is_disabled {
        active.is_disabled = Set(value);
    }
    if let Some(value) = input.is_site_admin {
        active.is_site_admin = Set(value);
    }
    active.updated_at = Set(Utc::now().fixed_offset());
    let updated = active.update(state.db()).await?;
    Ok(AdminUserDto::from(&updated))
}

/// 站点管理员强制关闭某个账号的两步验证，并让该账号重新登录。
pub async fn disable_totp(
    state: &AppState,
    actor_id: i64,
    target_id: i64,
) -> AppResult<AdminUserDto> {
    site::ensure_site_admin(state, actor_id).await?;
    let target = user::Entity::find_by_id(target_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("用户不存在".to_owned()))?;
    let now = Utc::now().fixed_offset();
    let new_version = target.token_version + 1;
    let txn = state.db().begin().await?;
    let mut active: user::ActiveModel = target.into();
    active.totp_secret = Set(None);
    active.totp_enabled = Set(false);
    active.token_version = Set(new_version);
    active.updated_at = Set(now);
    let updated = active.update(&txn).await?;
    refresh_token::Entity::update_many()
        .col_expr(
            refresh_token::Column::RevokedAt,
            sea_orm::sea_query::Expr::value(now),
        )
        .filter(refresh_token::Column::UserId.eq(target_id))
        .filter(refresh_token::Column::RevokedAt.is_null())
        .exec(&txn)
        .await?;
    txn.commit().await?;
    Ok(AdminUserDto::from(&updated))
}

/// 重置密码：生成临时密码、递增 token_version 并吊销全部刷新令牌。
pub async fn reset_password(
    state: &AppState,
    actor_id: i64,
    target_id: i64,
) -> AppResult<ResetPasswordDto> {
    site::ensure_site_admin(state, actor_id).await?;
    let target = user::Entity::find_by_id(target_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("用户不存在".to_owned()))?;
    let password = crypto::random_password();
    let hash = crypto::hash_password(&password)?;
    let now = Utc::now().fixed_offset();
    let new_version = target.token_version + 1;
    let txn = state.db().begin().await?;
    let mut active: user::ActiveModel = target.into();
    active.password_hash = Set(hash);
    active.token_version = Set(new_version);
    active.updated_at = Set(now);
    active.update(&txn).await?;
    refresh_token::Entity::update_many()
        .col_expr(
            refresh_token::Column::RevokedAt,
            sea_orm::sea_query::Expr::value(now),
        )
        .filter(refresh_token::Column::UserId.eq(target_id))
        .filter(refresh_token::Column::RevokedAt.is_null())
        .exec(&txn)
        .await?;
    txn.commit().await?;
    Ok(ResetPasswordDto { password })
}

/// 从 Excel 批量导入账号。
///
/// 列顺序：`email | name | password(可选) | is_site_admin(可选)`；
/// 第一行可以是表头（包含 email / 邮箱）。空密码会生成临时密码。
pub async fn import_excel(
    state: &AppState,
    actor_id: i64,
    bytes: Vec<u8>,
) -> AppResult<ImportUsersResult> {
    site::ensure_site_admin(state, actor_id).await?;
    if bytes.is_empty() {
        return Err(validation::invalid("file", "Excel 文件为空"));
    }
    if bytes.len() > 10 * 1024 * 1024 {
        return Err(validation::invalid("file", "Excel 文件不能超过 10MB"));
    }

    let mut workbook = open_workbook_auto_from_rs(Cursor::new(bytes))
        .map_err(|_| validation::invalid("file", "无法读取 Excel 文件"))?;
    let range = workbook
        .worksheet_range_at(0)
        .ok_or_else(|| validation::invalid("file", "Excel 中没有工作表"))?
        .map_err(|_| validation::invalid("file", "无法读取 Excel 工作表"))?;

    let mut created = 0_u32;
    let mut skipped = 0_u32;
    let mut errors = Vec::new();
    let mut temporary_passwords = Vec::new();
    let mut rows = range.rows().enumerate();
    if let Some((_, first)) = rows.next()
        && is_header(first)
    {
        // 跳过表头
    }
    for (index, row) in rows {
        let email = cell(row, 0);
        let name = cell(row, 1);
        let password = cell(row, 2);
        let site_admin = matches!(
            cell(row, 3).to_lowercase().as_str(),
            "1" | "true" | "yes" | "是"
        );
        if email.is_empty() && name.is_empty() {
            continue;
        }
        if created >= 1000 {
            errors.push(ImportErrorDto {
                row: index as u32 + 1,
                email,
                message: "单次最多导入 1000 个账号".to_owned(),
            });
            break;
        }
        let result = create_user(
            state,
            &email,
            &name,
            (!password.is_empty()).then_some(password.as_str()),
            site_admin,
        )
        .await;
        match result {
            Ok(created_user) => {
                created += 1;
                if let Some(password) = created_user.temporary_password {
                    temporary_passwords.push(TemporaryPasswordDto {
                        email: created_user.user.email,
                        password,
                    });
                }
            }
            Err(error) => {
                skipped += 1;
                errors.push(ImportErrorDto {
                    row: index as u32 + 1,
                    email,
                    message: error.to_string(),
                });
            }
        }
    }

    Ok(ImportUsersResult {
        created,
        skipped,
        errors,
        temporary_passwords,
    })
}

async fn create_user(
    state: &AppState,
    email: &str,
    name: &str,
    password: Option<&str>,
    is_site_admin: bool,
) -> AppResult<CreatedUserDto> {
    let email = validation::email(email)?;
    let name = validation::name(name)?;
    let (password, temporary) = match password {
        Some(password) => {
            validation::password(password)?;
            (password.to_owned(), None)
        }
        None => {
            let password = crypto::random_password();
            (password.clone(), Some(password))
        }
    };
    if user::Entity::find()
        .filter(user::Column::Email.eq(&email))
        .one(state.db())
        .await?
        .is_some()
    {
        return Err(AppError::Conflict("该邮箱已存在".to_owned()));
    }
    let now = Utc::now().fixed_offset();
    let model = user::ActiveModel {
        id: Set(ids::next_id()),
        email: Set(email),
        password_hash: Set(crypto::hash_password(&password)?),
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
    Ok(CreatedUserDto {
        user: AdminUserDto::from(&model),
        temporary_password: temporary,
    })
}

fn is_header(row: &[Data]) -> bool {
    let first = cell(row, 0).to_lowercase();
    first == "email" || first == "邮箱" || first == "e-mail"
}

fn cell(row: &[Data], index: usize) -> String {
    let Some(value) = row.get(index) else {
        return String::new();
    };
    let text = match value {
        Data::Bool(boolean) => boolean.to_string(),
        _ => value.as_string().unwrap_or_default(),
    };
    text.trim().to_owned()
}
