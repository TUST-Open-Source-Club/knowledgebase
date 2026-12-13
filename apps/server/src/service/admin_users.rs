//! 站点账号管理：列表、手工创建、禁用/启用、站点管理员授权、重置密码与 Excel 导入。
//!
//! 所有接口仅站点管理员可用；公开注册关闭后，账号只能通过本模块创建。

use std::collections::HashSet;
use std::io::Cursor;

use calamine::{Data, DataType, Reader, open_workbook_auto_from_rs};
use chrono::Utc;
use futures_util::{StreamExt, TryStreamExt};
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
use crate::error::{AppError, AppResult, FieldError};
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
    let hash = crypto::hash_password_async(password.clone()).await?;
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

pub const MAX_IMPORT_USERS: usize = 100;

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

    let range = tokio::task::spawn_blocking(move || {
        let mut workbook = open_workbook_auto_from_rs(Cursor::new(bytes))
            .map_err(|_| validation::invalid("file", "无法读取 Excel 文件"))?;
        workbook
            .worksheet_range_at(0)
            .ok_or_else(|| validation::invalid("file", "Excel 中没有工作表"))?
            .map_err(|_| validation::invalid("file", "无法读取 Excel 工作表"))
    })
    .await
    .map_err(|error| AppError::Internal(error.into()))??;

    // 阶段 1：同步校验、批内邮箱去重，并用单次 IN 查询过滤已存在邮箱。
    let mut skipped = 0_u32;
    let mut errors = Vec::new();
    let candidates = {
        let first_row = range.start().map_or(1, |(row, _)| row + 1);
        let mut rows = range
            .rows()
            .enumerate()
            .filter(|(_, row)| !cell(row, 0).is_empty() || !cell(row, 1).is_empty())
            .peekable();
        if rows.peek().is_some_and(|(_, first)| is_header(first)) {
            rows.next();
        }
        if rows.clone().nth(MAX_IMPORT_USERS).is_some() {
            return Err(AppError::Validation(vec![FieldError::new(
                "file",
                format!("单次最多导入 {MAX_IMPORT_USERS} 个账号，请拆分 Excel 分批导入"),
            )]));
        }

        let mut seen_emails = HashSet::new();
        let mut candidates = Vec::new();
        for (order, (index, row)) in rows.enumerate() {
            let row_number = first_row + index as u32;
            let raw_email = cell(row, 0);
            let name = cell(row, 1);
            let password = cell(row, 2);
            let is_site_admin = matches!(
                cell(row, 3).to_lowercase().as_str(),
                "1" | "true" | "yes" | "是"
            );
            let input = match validate_user_input(
                &raw_email,
                &name,
                (!password.is_empty()).then_some(password.as_str()),
            ) {
                Ok(input) => input,
                Err(error) => {
                    skipped += 1;
                    errors.push(ImportErrorDto {
                        row: row_number,
                        email: raw_email,
                        message: format_import_error(&error),
                    });
                    continue;
                }
            };
            if !seen_emails.insert(input.email.clone()) {
                skipped += 1;
                errors.push(ImportErrorDto {
                    row: row_number,
                    email: raw_email,
                    message: "Excel 中存在重复邮箱".to_owned(),
                });
                continue;
            }
            candidates.push(PendingImportUser {
                order,
                row: row_number,
                raw_email,
                input,
                is_site_admin,
            });
        }
        candidates
    };

    let to_create = if candidates.is_empty() {
        Vec::new()
    } else {
        let candidate_emails: Vec<String> = candidates
            .iter()
            .map(|item| item.input.email.clone())
            .collect();
        let existing_emails: HashSet<String> = user::Entity::find()
            .filter(user::Column::Email.is_in(candidate_emails))
            .all(state.db())
            .await?
            .into_iter()
            .map(|model| model.email)
            .collect();
        let mut to_create = Vec::with_capacity(candidates.len());
        for item in candidates {
            if existing_emails.contains(&item.input.email) {
                skipped += 1;
                errors.push(ImportErrorDto {
                    row: item.row,
                    email: item.raw_email,
                    message: "该邮箱已存在".to_owned(),
                });
            } else {
                to_create.push(item);
            }
        }
        to_create
    };
    errors.sort_by_key(|item| item.row);

    // 阶段 2：在事务外有界并发计算密码散列，并按原顺序整理。
    let mut created = 0_u32;
    let mut temporary_passwords = Vec::new();
    if !to_create.is_empty() {
        let concurrency = std::thread::available_parallelism()
            .map_or(2, |n| n.get())
            .clamp(1, 4);
        let mut hashed: Vec<(PendingImportUser, String)> = futures_util::stream::iter(to_create)
            .map(|item| async move {
                let hash = crypto::hash_password_async(item.input.password.clone()).await?;
                Ok::<_, AppError>((item, hash))
            })
            .buffer_unordered(concurrency)
            .try_collect()
            .await?;
        hashed.sort_by_key(|(item, _)| item.order);

        // 阶段 3：单个数据库事务内原子落库，避免部分写入导致临时密码丢失。
        let now = Utc::now().fixed_offset();
        let txn = state.db().begin().await?;
        for (item, password_hash) in hashed {
            let email = item.input.email;
            user::ActiveModel {
                id: Set(ids::next_id()),
                email: Set(email.clone()),
                password_hash: Set(password_hash),
                name: Set(item.input.name),
                avatar_url: Set(String::new()),
                totp_secret: Set(None),
                totp_enabled: Set(false),
                is_disabled: Set(false),
                token_version: Set(0),
                is_site_admin: Set(item.is_site_admin),
                created_at: Set(now),
                updated_at: Set(now),
            }
            .insert(&txn)
            .await?;
            created += 1;
            if let Some(password) = item.input.temporary_password {
                temporary_passwords.push(TemporaryPasswordDto { email, password });
            }
        }
        txn.commit().await?;
    }

    Ok(ImportUsersResult {
        created,
        skipped,
        errors,
        temporary_passwords,
    })
}

struct ValidatedUserInput {
    email: String,
    name: String,
    password: String,
    temporary_password: Option<String>,
}

struct PendingImportUser {
    order: usize,
    row: u32,
    raw_email: String,
    input: ValidatedUserInput,
    is_site_admin: bool,
}

fn validate_user_input(
    email: &str,
    name: &str,
    password: Option<&str>,
) -> AppResult<ValidatedUserInput> {
    let email = validation::email(email)?;
    let name = validation::name(name)?;
    let (password, temporary_password) = match password {
        Some(password) => {
            validation::password(password)?;
            (password.to_owned(), None)
        }
        None => {
            let password = crypto::random_password();
            (password.clone(), Some(password))
        }
    };
    Ok(ValidatedUserInput {
        email,
        name,
        password,
        temporary_password,
    })
}

fn format_import_error(error: &AppError) -> String {
    match error {
        AppError::Validation(fields) if !fields.is_empty() => fields
            .iter()
            .map(|field| field.message.as_str())
            .collect::<Vec<_>>()
            .join("；"),
        _ => error.to_string(),
    }
}

async fn create_user(
    state: &AppState,
    email: &str,
    name: &str,
    password: Option<&str>,
    is_site_admin: bool,
) -> AppResult<CreatedUserDto> {
    let input = validate_user_input(email, name, password)?;
    if user::Entity::find()
        .filter(user::Column::Email.eq(&input.email))
        .one(state.db())
        .await?
        .is_some()
    {
        return Err(AppError::Conflict("该邮箱已存在".to_owned()));
    }
    let now = Utc::now().fixed_offset();
    let model = user::ActiveModel {
        id: Set(ids::next_id()),
        email: Set(input.email),
        password_hash: Set(crypto::hash_password_async(input.password).await?),
        name: Set(input.name),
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
        temporary_password: input.temporary_password,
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
