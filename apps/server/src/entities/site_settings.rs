//! `site_settings`：站点身份与创建者信息的单例配置。

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "site_settings")]
pub struct Model {
    /// 固定为 1 的单例主键。
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: i32,
    pub site_name: String,
    pub site_short_name: String,
    pub site_subtitle: String,
    pub site_description: String,
    pub logo_url: String,
    pub creator_name: String,
    pub creator_url: String,
    pub footer_text: String,
    pub contact_email: String,
    /// 是否允许公开注册；关闭后只能由站点管理员手工创建账号。
    pub allow_registration: bool,
    pub updated_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
