//! 站点身份配置路由：公开读取，站点管理员更新。

use axum::{Json, Router, extract::State, routing::get};

use crate::auth::CurrentUser;
use crate::dto::{SiteSettingsDto, UpdateSiteSettingsInput};
use crate::error::AppResult;
use crate::service;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/", get(get_settings).patch(update_settings))
}

async fn get_settings(State(state): State<AppState>) -> AppResult<Json<SiteSettingsDto>> {
    Ok(Json(service::site::get(state.db()).await?))
}

async fn update_settings(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<UpdateSiteSettingsInput>,
) -> AppResult<Json<SiteSettingsDto>> {
    Ok(Json(service::site::update(&state, user.id, input).await?))
}
