//! `media`：上传的图片 / 视频 / 文件元数据（P1）。

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "media")]
pub struct Model {
    /// 不可猜测的存储键，同时作为访问路径参数。
    #[sea_orm(primary_key, auto_increment = false)]
    pub key: String,
    pub owner_id: i64,
    /// 关联文档；头像等全局媒体为 `None`。
    pub doc_id: Option<i64>,
    /// `avatar` / `doc-image` / `doc-file`。
    pub purpose: String,
    pub file_name: String,
    pub size: i64,
    pub mime: String,
    pub created_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::user::Entity",
        from = "Column::OwnerId",
        to = "super::user::Column::Id"
    )]
    Owner,
    #[sea_orm(
        belongs_to = "super::document::Entity",
        from = "Column::DocId",
        to = "super::document::Column::Id"
    )]
    Document,
}

impl Related<super::user::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Owner.def()
    }
}

impl Related<super::document::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Document.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
