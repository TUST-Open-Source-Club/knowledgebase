//! SeaORM 实体：与 `crates/migration` 中的表结构一一对应。
//!
//! 约定：
//! - 主键统一是应用层生成的雪花 ID（`i64`），因此 `auto_increment = false`；
//! - 时间字段统一 `DateTimeWithTimeZone`；
//! - 软删除字段（`documents.deleted_at`）用 `Option<DateTimeWithTimeZone>` 表示。

pub mod audit_log;
pub mod comment;
pub mod document;
pub mod document_version;
pub mod login_challenge;
pub mod media;
pub mod refresh_token;
pub mod share_link;
pub mod site_settings;
pub mod space;
pub mod space_group_grant;
pub mod space_member;
pub mod user;
pub mod user_group;
pub mod user_group_member;

pub use audit_log::Entity as AuditLog;
pub use comment::Entity as Comment;
pub use document::Entity as Document;
pub use document_version::Entity as DocumentVersion;
pub use login_challenge::Entity as LoginChallenge;
pub use media::Entity as Media;
pub use refresh_token::Entity as RefreshToken;
pub use share_link::Entity as ShareLink;
pub use site_settings::Entity as SiteSettings;
pub use space::Entity as Space;
pub use space_group_grant::Entity as SpaceGroupGrant;
pub use space_member::Entity as SpaceMember;
pub use user::Entity as User;
pub use user_group::Entity as UserGroup;
pub use user_group_member::Entity as UserGroupMember;
