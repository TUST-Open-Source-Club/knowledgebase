//! 请求 / 响应 DTO：字段名与 `docs/api.md` 保持一致。
//!
//! ID 在接口层统一序列化为字符串，时间统一输出 RFC 3339。

use chrono::{DateTime, FixedOffset};
use serde::{Deserialize, Serialize};

use crate::entities::{document, document_version, space, space_member, user};

/// 接口输出的时间格式。
pub fn format_time(value: &DateTime<FixedOffset>) -> String {
    value.to_rfc3339()
}

/// 用户摘要。
#[derive(Debug, Clone, Serialize)]
pub struct UserBrief {
    pub id: String,
    pub name: String,
    pub avatar_url: String,
}

impl From<&user::Model> for UserBrief {
    fn from(model: &user::Model) -> Self {
        Self {
            id: model.id.to_string(),
            name: model.name.clone(),
            avatar_url: model.avatar_url.clone(),
        }
    }
}

/// 用户完整信息。
#[derive(Debug, Clone, Serialize)]
pub struct UserDto {
    pub id: String,
    pub email: String,
    pub name: String,
    pub avatar_url: String,
    pub totp_enabled: bool,
    pub is_site_admin: bool,
    pub created_at: String,
}

impl UserDto {
    /// `include_email` 为 `false` 时（查看他人）隐藏邮箱，仅保留空串。
    pub fn from_model(model: &user::Model, include_email: bool) -> Self {
        Self {
            id: model.id.to_string(),
            email: if include_email {
                model.email.clone()
            } else {
                String::new()
            },
            name: model.name.clone(),
            avatar_url: model.avatar_url.clone(),
            totp_enabled: model.totp_enabled,
            is_site_admin: model.is_site_admin,
            created_at: format_time(&model.created_at),
        }
    }
}

/// 双 Token 响应。
#[derive(Debug, Clone, Serialize)]
pub struct AuthTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: &'static str,
    pub expires_in: i64,
}

/// 注册 / 登录成功响应：`User` + `AuthTokens`。
#[derive(Debug, Clone, Serialize)]
pub struct AuthResponse {
    pub user: UserDto,
    #[serde(flatten)]
    pub tokens: AuthTokens,
}

/// 空间角色。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpaceRole {
    Viewer = 1,
    Editor = 2,
    Admin = 3,
    Owner = 4,
}

impl SpaceRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Viewer => "VIEWER",
            Self::Editor => "EDITOR",
            Self::Admin => "ADMIN",
            Self::Owner => "OWNER",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "VIEWER" => Some(Self::Viewer),
            "EDITOR" => Some(Self::Editor),
            "ADMIN" => Some(Self::Admin),
            "OWNER" => Some(Self::Owner),
            _ => None,
        }
    }
}

/// 空间详情。
#[derive(Debug, Clone, Serialize)]
pub struct SpaceDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub owner_id: String,
    pub my_role: String,
    pub doc_count: i64,
    pub is_public: bool,
    pub public_slug: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl SpaceDto {
    pub fn from_model(model: &space::Model, my_role: String, doc_count: i64) -> Self {
        Self {
            id: model.id.to_string(),
            name: model.name.clone(),
            description: model.description.clone(),
            owner_id: model.owner_id.to_string(),
            my_role,
            doc_count,
            is_public: model.is_public,
            public_slug: model.public_slug.clone(),
            created_at: format_time(&model.created_at),
            updated_at: format_time(&model.updated_at),
        }
    }
}

/// 设置知识库公开访问。
#[derive(Debug, Deserialize)]
pub struct SetSpacePublicInput {
    pub public: bool,
    pub slug: Option<String>,
}

/// 公开访问设置结果。
#[derive(Debug, Clone, Serialize)]
pub struct SpacePublicDto {
    pub is_public: bool,
    pub slug: Option<String>,
    pub url: Option<String>,
}

/// 空间成员。
#[derive(Debug, Clone, Serialize)]
pub struct SpaceMemberDto {
    pub user: UserBrief,
    pub role: String,
    pub joined_at: String,
}

impl SpaceMemberDto {
    pub fn from_models(member: &space_member::Model, user: &user::Model) -> Self {
        Self {
            user: UserBrief::from(user),
            role: member.role.clone(),
            joined_at: format_time(&member.joined_at),
        }
    }
}

/// 全局用户组。
#[derive(Debug, Clone, Serialize)]
pub struct UserGroupDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub member_count: i64,
    pub created_at: String,
}

/// 全局用户组成员。
#[derive(Debug, Clone, Serialize)]
pub struct UserGroupMemberDto {
    pub group_id: String,
    pub user: UserBrief,
    pub joined_at: String,
}

/// 全局用户组详情。
#[derive(Debug, Clone, Serialize)]
pub struct UserGroupDetailDto {
    pub group: UserGroupDto,
    pub members: Vec<UserGroupMemberDto>,
}

/// 创建全局用户组。
#[derive(Debug, Deserialize)]
pub struct CreateUserGroupInput {
    pub name: String,
    pub description: Option<String>,
}

/// 修改全局用户组。
#[derive(Debug, Deserialize)]
pub struct UpdateUserGroupInput {
    pub name: Option<String>,
    pub description: Option<String>,
}

/// 全局用户组成员输入。
#[derive(Debug, Deserialize)]
pub struct AddUserGroupMemberInput {
    pub user_id: String,
}

/// 空间上的用户组授权。
#[derive(Debug, Clone, Serialize)]
pub struct SpaceGroupGrantDto {
    pub space_id: String,
    pub group: UserGroupDto,
    pub permission: String,
    pub created_at: String,
}

/// 给空间授权用户组。
#[derive(Debug, Deserialize)]
pub struct GrantSpaceGroupInput {
    pub group_id: String,
    pub permission: String,
}

/// 文档元数据。
#[derive(Debug, Clone, Serialize)]
pub struct DocumentMetaDto {
    pub id: String,
    pub space_id: String,
    pub parent_id: Option<String>,
    pub title: String,
    pub format: String,
    pub revision: i64,
    pub sort_order: i64,
    pub created_by: UserBrief,
    pub updated_by: UserBrief,
    pub created_at: String,
    pub updated_at: String,
}

impl DocumentMetaDto {
    pub fn from_model(
        model: &document::Model,
        created_by: &user::Model,
        updated_by: &user::Model,
    ) -> Self {
        Self {
            id: model.id.to_string(),
            space_id: model.space_id.to_string(),
            parent_id: model.parent_id.map(|id| id.to_string()),
            title: model.title.clone(),
            format: model.format.clone(),
            revision: model.revision,
            sort_order: model.sort_order,
            created_by: UserBrief::from(created_by),
            updated_by: UserBrief::from(updated_by),
            created_at: format_time(&model.created_at),
            updated_at: format_time(&model.updated_at),
        }
    }
}

/// 文档全量内容。
#[derive(Debug, Clone, Serialize)]
pub struct DocumentContentDto {
    pub doc_id: String,
    pub revision: i64,
    pub format: String,
    pub content: String,
    pub updated_by: UserBrief,
    pub updated_at: String,
}

impl DocumentContentDto {
    pub fn from_model(model: &document::Model, updated_by: &user::Model) -> Self {
        Self {
            doc_id: model.id.to_string(),
            revision: model.revision,
            format: model.format.clone(),
            content: model.content.clone(),
            updated_by: UserBrief::from(updated_by),
            updated_at: format_time(&model.updated_at),
        }
    }

    pub fn from_version(
        doc_id: i64,
        version: &document_version::Model,
        saved_by: &user::Model,
    ) -> Self {
        Self {
            doc_id: doc_id.to_string(),
            revision: version.version,
            format: "markdown".to_owned(),
            content: version.content.clone(),
            updated_by: UserBrief::from(saved_by),
            updated_at: format_time(&version.saved_at),
        }
    }
}

/// 版本元数据。
#[derive(Debug, Clone, Serialize)]
pub struct VersionMetaDto {
    pub version: i64,
    pub title: String,
    pub saved_by: UserBrief,
    pub saved_at: String,
    pub note: Option<String>,
    pub size: i64,
}

impl VersionMetaDto {
    pub fn from_models(version: &document_version::Model, saved_by: &user::Model) -> Self {
        Self {
            version: version.version,
            title: version.title.clone(),
            saved_by: UserBrief::from(saved_by),
            saved_at: format_time(&version.saved_at),
            note: version.note.clone(),
            size: version.size_bytes,
        }
    }
}

/// 分页 query 参数。
#[derive(Debug, Clone, Deserialize)]
pub struct PageQuery {
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

impl PageQuery {
    pub fn page(&self) -> u32 {
        self.page.unwrap_or(1).max(1)
    }

    pub fn page_size(&self) -> u32 {
        self.page_size.unwrap_or(20).clamp(1, 100)
    }

    pub fn offset(&self) -> u64 {
        u64::from(self.page().saturating_sub(1)) * u64::from(self.page_size())
    }

    pub fn limit(&self) -> u64 {
        u64::from(self.page_size())
    }
}

/// 统一分页响应。
#[derive(Debug, Clone, Serialize)]
pub struct PageResult<T> {
    pub total: i64,
    pub page: u32,
    pub page_size: u32,
    pub items: Vec<T>,
}

impl<T> PageResult<T> {
    pub fn new(total: i64, query: &PageQuery, items: Vec<T>) -> Self {
        Self {
            total,
            page: query.page(),
            page_size: query.page_size(),
            items,
        }
    }
}

/// 站点身份配置。
#[derive(Debug, Clone, Serialize)]
pub struct SiteSettingsDto {
    pub site_name: String,
    pub site_short_name: String,
    pub site_subtitle: String,
    pub site_description: String,
    pub logo_url: String,
    pub creator_name: String,
    pub creator_url: String,
    pub footer_text: String,
    pub contact_email: String,
    pub allow_registration: bool,
    pub updated_at: String,
}

impl From<&crate::entities::site_settings::Model> for SiteSettingsDto {
    fn from(model: &crate::entities::site_settings::Model) -> Self {
        Self {
            site_name: model.site_name.clone(),
            site_short_name: model.site_short_name.clone(),
            site_subtitle: model.site_subtitle.clone(),
            site_description: model.site_description.clone(),
            logo_url: model.logo_url.clone(),
            creator_name: model.creator_name.clone(),
            creator_url: model.creator_url.clone(),
            footer_text: model.footer_text.clone(),
            contact_email: model.contact_email.clone(),
            allow_registration: model.allow_registration,
            updated_at: format_time(&model.updated_at),
        }
    }
}

/// 站点身份更新输入。
#[derive(Debug, Deserialize)]
pub struct UpdateSiteSettingsInput {
    pub site_name: Option<String>,
    pub site_short_name: Option<String>,
    pub site_subtitle: Option<String>,
    pub site_description: Option<String>,
    pub logo_url: Option<String>,
    pub creator_name: Option<String>,
    pub creator_url: Option<String>,
    pub footer_text: Option<String>,
    pub contact_email: Option<String>,
    pub allow_registration: Option<bool>,
}

/// 注册输入。
#[derive(Debug, Deserialize)]
pub struct RegisterInput {
    pub email: String,
    pub password: String,
    pub name: String,
}

/// 登录输入。
#[derive(Debug, Deserialize)]
pub struct LoginInput {
    pub email: String,
    pub password: String,
}

/// 2FA 登录输入。
#[derive(Debug, Deserialize)]
pub struct TwoFactorLoginInput {
    pub challenge_id: String,
    pub code: String,
}

/// 刷新令牌输入。
#[derive(Debug, Deserialize)]
pub struct RefreshInput {
    pub refresh_token: String,
}

/// 修改密码输入。
#[derive(Debug, Deserialize)]
pub struct ChangePasswordInput {
    pub old_password: String,
    pub new_password: String,
}

/// TOTP 验证码输入。
#[derive(Debug, Deserialize)]
pub struct TotpCodeInput {
    pub code: String,
}

/// TOTP 绑定输入：可粘贴已有密钥，留空则生成新密钥。
#[derive(Debug, Default, Deserialize)]
pub struct TotpSetupInput {
    pub secret: Option<String>,
}

/// 个人资料更新输入。
#[derive(Debug, Deserialize)]
pub struct UpdateUserInput {
    pub name: Option<String>,
    pub avatar_url: Option<String>,
}

/// 空间创建 / 更新输入。
#[derive(Debug, Deserialize)]
pub struct SpaceInput {
    pub name: String,
    pub description: Option<String>,
}

/// 空间局部更新输入。
#[derive(Debug, Deserialize)]
pub struct SpacePatchInput {
    pub name: Option<String>,
    pub description: Option<String>,
}

/// 添加空间成员输入。
#[derive(Debug, Deserialize)]
pub struct AddMemberInput {
    pub user_id: String,
    pub role: String,
}

/// 修改成员角色输入。
#[derive(Debug, Deserialize)]
pub struct UpdateMemberInput {
    pub role: String,
}

/// 文档列表 query。
#[derive(Debug, Deserialize)]
pub struct DocumentListQuery {
    pub parent_id: Option<String>,
    pub keyword: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

impl DocumentListQuery {
    pub fn page_query(&self) -> PageQuery {
        PageQuery {
            page: self.page,
            page_size: self.page_size,
        }
    }
}

/// 局部更新后的 revision 响应。
#[derive(Debug, Clone, Serialize)]
pub struct RevisionResponse {
    pub revision: i64,
}

/// 文档创建输入。
#[derive(Debug, Deserialize)]
pub struct CreateDocumentInput {
    pub title: String,
    pub parent_id: Option<String>,
    pub format: Option<String>,
}

/// 文档局部更新输入。
#[derive(Debug, Deserialize)]
pub struct PatchDocumentInput {
    pub title: Option<String>,
    pub parent_id: Option<String>,
    pub sort_order: Option<i64>,
}

/// 全量保存输入。
#[derive(Debug, Deserialize)]
pub struct PutContentInput {
    pub base_rev: Option<i64>,
    pub content: String,
    /// 是否生成历史版本；自动保存 / 协作回写可设为 false。
    pub create_version: Option<bool>,
}

/// 局部更新输入。
#[derive(Debug, Deserialize)]
pub struct PatchContentInput {
    pub base_rev: i64,
    pub ops: Vec<ContentOp>,
    /// 是否生成历史版本；自动保存可设为 false。
    pub create_version: Option<bool>,
}

/// 局部更新操作。
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ContentOp {
    Replace {
        start: usize,
        end: usize,
        text: String,
    },
    Insert {
        pos: usize,
        text: String,
    },
    Delete {
        start: usize,
        end: usize,
    },
}

/// 版本 diff query。
#[derive(Debug, Deserialize)]
pub struct DiffQuery {
    pub base: Option<i64>,
}

/// 评论查询参数。
#[derive(Debug, Deserialize)]
pub struct CommentQuery {
    pub resolved: Option<bool>,
    pub anchor: Option<String>,
}

/// 评论锚点。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommentAnchor {
    #[serde(rename = "type")]
    pub kind: String,
    pub start: usize,
    pub end: usize,
}

impl CommentAnchor {
    pub fn is_valid(&self) -> bool {
        self.kind == "text" && self.start < self.end
    }
}

/// 公开分享链接。
#[derive(Debug, Clone, Serialize)]
pub struct ShareLinkDto {
    pub token: String,
    pub url: String,
    pub resource_type: String,
    pub resource_id: String,
    pub created_at: String,
}

/// 公开文档响应。
#[derive(Debug, Clone, Serialize)]
pub struct PublicDocumentDto {
    pub document: DocumentMetaDto,
    pub content: DocumentContentDto,
}

/// 公开空间响应。
#[derive(Debug, Clone, Serialize)]
pub struct PublicSpaceDto {
    pub space: SpaceDto,
    pub documents: Vec<DocumentMetaDto>,
}

/// 站点管理员看到的用户信息。
#[derive(Debug, Clone, Serialize)]
pub struct AdminUserDto {
    pub id: String,
    pub email: String,
    pub name: String,
    pub avatar_url: String,
    pub totp_enabled: bool,
    pub is_disabled: bool,
    pub is_site_admin: bool,
    pub created_at: String,
}

impl From<&crate::entities::user::Model> for AdminUserDto {
    fn from(model: &crate::entities::user::Model) -> Self {
        Self {
            id: model.id.to_string(),
            email: model.email.clone(),
            name: model.name.clone(),
            avatar_url: model.avatar_url.clone(),
            totp_enabled: model.totp_enabled,
            is_disabled: model.is_disabled,
            is_site_admin: model.is_site_admin,
            created_at: format_time(&model.created_at),
        }
    }
}

/// 手工创建账号输入。
#[derive(Debug, Deserialize)]
pub struct AdminCreateUserInput {
    pub email: String,
    pub name: String,
    pub password: Option<String>,
    pub is_site_admin: Option<bool>,
}

/// 账号管理更新输入。
#[derive(Debug, Deserialize)]
pub struct AdminUpdateUserInput {
    pub name: Option<String>,
    pub is_disabled: Option<bool>,
    pub is_site_admin: Option<bool>,
}

/// 账号列表 query。
#[derive(Debug, Deserialize)]
pub struct AdminUserQuery {
    pub q: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

impl AdminUserQuery {
    pub fn page_query(&self) -> PageQuery {
        PageQuery {
            page: self.page,
            page_size: self.page_size,
        }
    }
}

/// 手工创建账号结果；临时密码只返回一次。
#[derive(Debug, Clone, Serialize)]
pub struct CreatedUserDto {
    pub user: AdminUserDto,
    pub temporary_password: Option<String>,
}

/// 重置密码结果。
#[derive(Debug, Clone, Serialize)]
pub struct ResetPasswordDto {
    pub password: String,
}

/// 批量导入错误。
#[derive(Debug, Clone, Serialize)]
pub struct ImportErrorDto {
    pub row: u32,
    pub email: String,
    pub message: String,
}

/// 批量导入结果。
#[derive(Debug, Clone, Serialize)]
pub struct ImportUsersResult {
    pub created: u32,
    pub skipped: u32,
    pub errors: Vec<ImportErrorDto>,
    pub temporary_passwords: Vec<TemporaryPasswordDto>,
}

/// 批量导入生成的临时密码。
#[derive(Debug, Clone, Serialize)]
pub struct TemporaryPasswordDto {
    pub email: String,
    pub password: String,
}

/// 公开空间摘要（首页探索列表）。
#[derive(Debug, Clone, Serialize)]
pub struct PublicSpaceSummary {
    /// 兼容旧分享接口；公开空间里等于 slug。
    pub token: String,
    /// 干净公开地址 slug，例如 `/share/s/frontend-handbook`。
    pub slug: String,
    pub space_id: String,
    pub name: String,
    pub description: String,
    pub doc_count: i64,
    pub updated_at: String,
}

/// 审计日志。
#[derive(Debug, Clone, Serialize)]
pub struct AuditLogDto {
    pub id: String,
    pub space_id: String,
    pub actor: UserBrief,
    pub action: String,
    pub target_type: String,
    pub target_id: Option<String>,
    pub details: Option<serde_json::Value>,
    pub created_at: String,
}

/// 评论创建输入。
#[derive(Debug, Deserialize)]
pub struct CommentInput {
    pub anchor: Option<CommentAnchor>,
    pub body: String,
}

/// 回复输入。
#[derive(Debug, Deserialize)]
pub struct ReplyInput {
    pub body: String,
}

/// 评论响应（含线程回复）。
#[derive(Debug, Clone, Serialize)]
pub struct CommentDto {
    pub id: String,
    pub doc_id: String,
    pub anchor: Option<CommentAnchor>,
    pub body: String,
    pub author: UserBrief,
    pub replies: Vec<CommentDto>,
    pub resolved: bool,
    pub created_at: String,
}

/// 媒体元数据。
#[derive(Debug, Clone, Serialize)]
pub struct MediaMeta {
    pub key: String,
    pub url: String,
    pub file_name: String,
    pub size: i64,
    pub mime: String,
    pub created_at: String,
}

/// 搜索结果。
#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    pub doc_id: String,
    pub space_id: String,
    pub doc_title: String,
    pub snippet: String,
    pub updated_at: String,
}

/// 搜索 query。
#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub q: Option<String>,
    pub space_id: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

impl SearchQuery {
    pub fn page_query(&self) -> PageQuery {
        PageQuery {
            page: self.page,
            page_size: self.page_size,
        }
    }
}

/// diff 响应。
#[derive(Debug, Clone, Serialize)]
pub struct DiffResult {
    pub base: i64,
    pub target: i64,
    pub format: &'static str,
    pub diff: String,
}

/// WebSocket 票据输入。
#[derive(Debug, Deserialize)]
pub struct TicketInput {
    pub doc_id: String,
}

/// WebSocket 票据响应。
#[derive(Debug, Clone, Serialize)]
pub struct TicketResponse {
    pub ticket: String,
    pub expires_in: i64,
}
