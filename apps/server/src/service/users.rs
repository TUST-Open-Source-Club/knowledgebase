//! 用户查询与个人资料。

use sea_orm::{ColumnTrait, Condition, EntityTrait, QueryFilter, QuerySelect};

use crate::dto::{UserBrief, UserDto};
use crate::entities::user;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

/// 查看用户公开信息；仅本人能看到完整邮箱。
pub async fn get_user(state: &AppState, target_id: i64, current_id: i64) -> AppResult<UserDto> {
    let model = user::Entity::find_by_id(target_id)
        .one(state.db())
        .await?
        .ok_or_else(|| AppError::NotFound("用户不存在".to_owned()))?;
    Ok(UserDto::from_model(&model, target_id == current_id))
}

/// 按昵称 / 邮箱搜索用户，供成员邀请与 @提及 使用。
pub async fn search_users(state: &AppState, q: &str) -> AppResult<Vec<UserBrief>> {
    let keyword = q.trim();
    if keyword.is_empty() {
        return Ok(Vec::new());
    }
    if keyword.chars().count() > 64 {
        return Err(crate::validation::invalid(
            "q",
            "搜索关键词不能超过 64 个字符",
        ));
    }
    let pattern = format!("%{keyword}%");
    let users = user::Entity::find()
        .filter(
            Condition::any()
                .add(user::Column::Name.like(pattern.clone()))
                .add(user::Column::Email.like(pattern)),
        )
        .limit(20)
        .all(state.db())
        .await?;
    Ok(users.iter().map(UserBrief::from).collect())
}
