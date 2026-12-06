//! 站点账号管理路由（仅站点管理员）。

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::StatusCode,
    routing::{get, post},
};

use crate::auth::CurrentUser;
use crate::dto::{
    AdminCreateUserInput, AdminUpdateUserInput, AdminUserDto, AdminUserQuery, CreatedUserDto,
    ImportUsersResult, PageResult, ResetPasswordDto,
};
use crate::error::AppResult;
use crate::ids;
use crate::service;
use crate::state::AppState;
use crate::validation;

/// `/api/v1/admin` 路由。
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/users", get(list_users).post(create_user))
        .route("/users/import", post(import_users))
        .route("/users/{id}", axum::routing::patch(update_user))
        .route("/users/{id}/reset-password", post(reset_password))
        .route("/users/{id}/totp/disable", post(disable_totp))
        .layer(DefaultBodyLimit::max(12 * 1024 * 1024))
}

async fn list_users(
    State(state): State<AppState>,
    user: CurrentUser,
    Query(query): Query<AdminUserQuery>,
) -> AppResult<Json<PageResult<AdminUserDto>>> {
    Ok(Json(
        service::admin_users::list(&state, user.id, &query).await?,
    ))
}

async fn create_user(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<AdminCreateUserInput>,
) -> AppResult<(StatusCode, Json<CreatedUserDto>)> {
    let created = service::admin_users::create(&state, user.id, input).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn update_user(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    Json(input): Json<AdminUpdateUserInput>,
) -> AppResult<Json<AdminUserDto>> {
    let target = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::admin_users::update(&state, user.id, target, input).await?,
    ))
}

async fn disable_totp(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<Json<AdminUserDto>> {
    let target = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::admin_users::disable_totp(&state, user.id, target).await?,
    ))
}

async fn reset_password(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<Json<ResetPasswordDto>> {
    let target = ids::parse_id(&id, "id")?;
    Ok(Json(
        service::admin_users::reset_password(&state, user.id, target).await?,
    ))
}

async fn import_users(
    State(state): State<AppState>,
    user: CurrentUser,
    mut multipart: Multipart,
) -> AppResult<Json<ImportUsersResult>> {
    let mut file: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| validation::invalid("file", "multipart 解析失败"))?
    {
        if field.name() == Some("file") {
            let bytes = field
                .bytes()
                .await
                .map_err(|_| validation::invalid("file", "Excel 文件读取失败"))?;
            file = Some(bytes.to_vec());
        } else {
            let _ = field.bytes().await;
        }
    }
    let bytes = file.ok_or_else(|| validation::invalid("file", "缺少 file 字段"))?;
    Ok(Json(
        service::admin_users::import_excel(&state, user.id, bytes).await?,
    ))
}
