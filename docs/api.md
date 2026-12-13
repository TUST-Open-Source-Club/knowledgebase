# 前后端接口文档

**版本**：v0\.1（设计稿）　**日期**：2026\-09\-16　**项目**：KnowledgeBase / Firmament（类语雀文档协作平台）**状态**：v0.1 契约；P0/P1 接口已由 Rust 后端实现并通过集成测试，P2（Yjs 实时协作、公开分享、操作审计、树形目录）、站点身份配置与两级账号管理已实现。实现过程中如有变更需同步修订本文档。**输入**：[项目总览](https://dcnj5nferhi3.feishu.cn/wiki/VOT5wyPwhixkJykVPnYcSVkJnKc)、前端排期（阶段二提及的 `/documents/:id/content`、`/spaces/*`、`/spaces/:id/members` 等路径）。

## 1\. 概述

### 1\.1 基础信息

|项|约定|
|---|---|
|Base URL|`/api/v1`|
|协议|HTTPS（生产）；开发环境 HTTP|
|数据格式|JSON（UTF\-8），文档内容为 Markdown 字符串|
|ID|全部为字符串（推荐雪花 ID），前端不做数值运算|
|时间|ISO 8601，如 `2026-09-16T13:30:00+08:00`|

### 1\.2 认证

- 除登录/注册、公开分享与 `GET /site` 外，所有接口需要 `Authorization: Bearer <access_token>`。

- 双 Token：`access_token`（2 小时）\+ `refresh_token`（30 天，建议 httpOnly Cookie，见 §12 待定事项）。

- 支持 TOTP 两步验证（2FA）：登录时若启用 2FA，先返回挑战，再提交验证码换 Token（见 §2）。

### 1\.3 响应与错误

成功：HTTP 2xx，body 为资源本身（不再外包一层）。

失败：HTTP 4xx/5xx，body 统一为：

```JSON
{
  "error": {
    "code": "CONFLICT",
    "message": "文档已被他人修改，请刷新后重试",
    "details": {}
  }
}

```

|HTTP|code|说明|
|---|---|---|
|400|`VALIDATION_FAILED`|参数校验失败，`details` 给出字段级错误|
|401|`UNAUTHORIZED`|未登录或 Token 失效|
|401|`TWO_FACTOR_REQUIRED`|需要第二步验证，`details.challenge_id`|
|403|`FORBIDDEN`|已登录但无权限|
|403|`ACCOUNT_DISABLED`|账号被禁用|
|404|`NOT_FOUND`|资源不存在或不可见|
|409|`CONFLICT`|版本冲突 / 重名 / 状态不允许|
|429|`RATE_LIMITED`|触发限流|
|500|`INTERNAL`|服务器内部错误|

### 1\.4 分页

列表接口统一 query 参数：`page`（从 1 开始）、`page_size`（默认 20，最大 100）。响应统一为：

```JSON
{ "total": 135, "page": 1, "page_size": 20, "items": [] }

```

## 2\. 认证模块 `/auth`

|方法|路径|权限|请求体|响应|
|---|---|---|---|---|
|POST|`/api/v1/auth/register`|公开（站点关闭注册时返回 403）|`RegisterInput`|`AuthTokens` \+ `User`|
|POST|`/api/v1/auth/login`|公开|`{ email, password }`|`AuthTokens` \+ `User`；若开启 2FA 则 401 `TWO_FACTOR_REQUIRED`|
|POST|`/api/v1/auth/login/2fa`|公开|`{ challenge_id, code }`|`AuthTokens` \+ `User`|
|POST|`/api/v1/auth/refresh`|公开（携 refresh\_token）|`{ refresh_token }`|`AuthTokens`|
|POST|`/api/v1/auth/logout`|登录|\-|`204`|
|GET|`/api/v1/auth/me`|登录|\-|`User`|
|POST|`/api/v1/auth/password`|登录|`{ old_password, new_password }`|`204`，其他端 Token 全部失效|
|POST|`/api/v1/auth/totp/setup`|登录|body `{ secret? }`（粘贴已有 Base32 密钥；留空生成）|`{ secret, otpauth_url }`|
|POST|`/api/v1/auth/totp/enable`|登录|`{ code }`|`204`|
|POST|`/api/v1/auth/totp/disable`|登录|`{ code }`|`204`|

**RegisterInput**

|字段|类型|必填|说明|
|---|---|---|---|
|`email`|string|是|邮箱，全局唯一|
|`password`|string|是|至少 8 位，含字母与数字|
|`name`|string|是|昵称，2\-32 字符|

**AuthTokens**

|字段|类型|说明|
|---|---|---|
|`access_token`|string|2 小时有效|
|`refresh_token`|string|30 天有效|
|`token_type`|string|固定 `Bearer`|
|`expires_in`|number|access\_token 有效期秒数|

## 3\. 用户模块 `/users`

|方法|路径|权限|请求/参数|响应|
|---|---|---|---|---|
|GET|`/api/v1/users/{id}`|登录|path `id`|`User`（公开字段）|
|PATCH|`/api/v1/users/me`|登录|body `{ name?, avatar_url? }`|`User`|
|GET|`/api/v1/users/search`|登录|query `q`|`UserBrief[]`（@提及、成员邀请用）|

**User**

|字段|类型|
|---|---|
|`id`|string|
|`email`|string（仅本人可见完整值）|
|`name`|string|
|`avatar_url`|string|
|`totp_enabled`|boolean（仅本人）|
|`is_site_admin`|boolean（是否站点管理员；管理员可管理账号与站点身份）|
|`created_at`|string|

## 4\. 空间模块 `/spaces`

空间是文档的顶层组织单位，类比语雀的"团队/知识库"。

|方法|路径|权限|请求/参数|响应|
|---|---|---|---|---|
|GET|`/api/v1/spaces`|登录|query `page`、`page_size`|PageResult of `Space`（我加入的）|
|POST|`/api/v1/spaces`|登录|body `{ name, description? }`|`Space`（创建者为 OWNER）|
|GET|`/api/v1/spaces/{id}`|空间成员|path `id`|`Space`|
|PATCH|`/api/v1/spaces/{id}`|OWNER|body `{ name?, description? }`|`Space`|
|DELETE|`/api/v1/spaces/{id}`|OWNER|path `id`|`204`（空间内文档一并删除，需前端二次确认）|
|PUT|`/api/v1/spaces/{id}/public`|OWNER|body `{ public, slug? }`|`SpacePublic`（公开知识库开关与干净地址）|
|GET|`/api/v1/admin/groups`|站点管理员|\-|`UserGroup[]`|
|POST|`/api/v1/admin/groups`|站点管理员|body `{ name, description? }`|`UserGroup`|
|PATCH|`/api/v1/admin/groups/{id}`|站点管理员|body `{ name?, description? }`|`UserGroup`|
|DELETE|`/api/v1/admin/groups/{id}`|站点管理员|\-|`204`|
|GET|`/api/v1/admin/groups/{id}`|站点管理员|\-|`{ group, members }`|
|POST|`/api/v1/admin/groups/{id}/members`|站点管理员|body `{ user_id }`|`{ group, members }`|
|DELETE|`/api/v1/admin/groups/{id}/members/{user_id}`|站点管理员|\-|`{ group, members }`|
|GET|`/api/v1/spaces/{id}/group-grants`|ADMIN 及以上|\-|`SpaceGroupGrant[]`|
|POST|`/api/v1/spaces/{id}/group-grants`|ADMIN 及以上|body `{ group_id, permission }`|`SpaceGroupGrant`|
|DELETE|`/api/v1/spaces/{id}/group-grants/{group_id}`|ADMIN 及以上|\-|`204`|
|GET|`/api/v1/spaces/{id}/members`|空间成员|query `page`、`page_size`|PageResult of `SpaceMember`|
|POST|`/api/v1/spaces/{id}/members`|OWNER/ADMIN|body `{ user_id, role }`|`SpaceMember`|
|PATCH|`/api/v1/spaces/{id}/members/{userId}`|OWNER/ADMIN|body `{ role }`|`SpaceMember`（OWNER 角色不可被修改）|
|DELETE|`/api/v1/spaces/{id}/members/{userId}`|OWNER/ADMIN|path|`204`（OWNER 不可移除）|

**Space**

|字段|类型|
|---|---|
|`id`|string|
|`name`|string|
|`description`|string|
|`owner_id`|string|
|`my_role`|`SpaceRole`（当前用户在该空间的角色，仅列表/详情返回）|
|`doc_count`|number|
|`is_public`|boolean（是否为公开知识库）|
|`public_slug`|string \| null（公开地址 slug）|
|`created_at` / `updated_at`|string|

**SpaceMember**

|字段|类型|
|---|---|
|`user`|`UserBrief`|
|`role`|`SpaceRole`|
|`joined_at`|string|

**SpaceRole**：`OWNER`（所有者）/ `ADMIN`（管理员）/ `EDITOR`（可编辑）/ `VIEWER`（只读）。权限矩阵：

|操作|OWNER|ADMIN|EDITOR|VIEWER|
|---|---|---|---|---|
|查看空间与文档|✅|✅|✅|✅|
|创建/编辑文档|✅|✅|✅|❌|
|管理成员|✅|✅|❌|❌|
|修改空间设置/删除空间|✅|❌|❌|❌|

## 5\. 文档模块 `/documents`

### 5\.1 文档元数据

|方法|路径|权限|请求/参数|响应|
|---|---|---|---|---|
|GET|`/api/v1/spaces/{id}/documents`|空间成员|query `parent_id?`、`keyword?`、`page`、`page_size`|PageResult of `DocumentMeta`|
|POST|`/api/v1/spaces/{id}/documents`|EDITOR 及以上|body `{ title, parent_id?, format: "markdown" }`|`DocumentMeta`|
|GET|`/api/v1/documents/{id}`|空间成员|path `id`|`DocumentMeta`|
|PATCH|`/api/v1/documents/{id}`|EDITOR 及以上|body `{ title?, parent_id?, sort_order? }`|`DocumentMeta`（重名返回 409）|
|DELETE|`/api/v1/documents/{id}`|EDITOR 及以上|path `id`|`204`（进入回收站，见 §5\.4）|

**DocumentMeta**

|字段|类型|
|---|---|
|`id`|string|
|`space_id`|string|
|`parent_id`|string（空串或 null 表示空间根目录；树形结构 v2 再启用，v1 全部平铺）|
|`title`|string|
|`format`|`markdown`|
|`revision`|number（内容版本号，每次内容变更 \+1）|
|`sort_order`|number（同一父节点下的排序值，越小越靠前）|
|`created_by` / `updated_by`|`UserBrief`|
|`created_at` / `updated_at`|string|

### 5\.2 文档内容

> `create_version` 默认 `true`；自动保存 / 实时协作回写可传 `false`，只更新正文与 `revision`，不生成历史快照。手动保存传 `true` 生成可回滚版本。

|方法|路径|权限|请求/参数|响应|
|---|---|---|---|---|
|GET|`/api/v1/documents/{id}/content`|空间成员|path `id`|`DocumentContent`（全量 Markdown）|
|POST|`/api/v1/documents/{id}/content`|EDITOR 及以上|body `{ content, base_rev?, create_version? }`|`DocumentContent`（全量覆盖保存；兼容 WAF 对 PUT 的拦截）|
|PUT|`/api/v1/documents/{id}/content`|EDITOR 及以上|body `{ content, base_rev?, create_version? }`|`DocumentContent`（同 POST，保留兼容）|
|PATCH|`/api/v1/documents/{id}/content`|EDITOR 及以上|body `{ base_rev, ops, create_version? }`|`{ revision }`（局部更新，乐观锁）|

**DocumentContent**

```JSON
{
  "doc_id": "string",
  "revision": 12,
  "format": "markdown",
  "content": "# 标题\n\n正文……",
  "updated_by": { "id": "string", "name": "string", "avatar_url": "string" },
  "updated_at": "string"
}

```

POST / PUT 全量保存时，编辑器传入读取正文时的 `base_rev`。省略时兼容旧客户端，使用本次请求读取的版本。基线不匹配或并发更新失败时返回 **409 CONFLICT**，`error.details.revision` 为服务端最新版本，不写入正文或快照。

**PATCH 语义**（乐观锁，多人编辑的降级方案）：

```JSON
{
  "base_rev": 12,
  "ops": [
    { "type": "replace", "start": 120, "end": 158, "text": "新内容" },
    { "type": "insert", "pos": 300, "text": "插入文本" },
    { "type": "delete", "start": 40, "end": 55 }
  ]
}

```

- 服务端校验 `base_rev` 与当前 `revision` 一致才应用；不一致返回 **409**，`details` 携带服务端最新 `revision`，前端提示用户刷新或自动合并。

- 字符偏移基于 UTF\-8 字符串（与 Milkdown 序列化输出对齐，见 §12 待定事项）。

### 5\.3 文档树/移动

P2 已启用 `parent_id` 树形目录：`GET /spaces/{id}/documents` 返回平铺列表（含 `parent_id` 与 `sort_order`），前端按父节点组装树；移动文档使用 `PATCH /documents/{id}` 修改 `parent_id`，同级排序使用 `sort_order`。服务端拒绝把文档移动到自己的后代下（400）。

### 5\.4 回收站（P1）

|方法|路径|权限|说明|
|---|---|---|---|
|GET|`/api/v1/spaces/{id}/trash`|空间成员|已删除文档列表，保留 30 天|
|POST|`/api/v1/documents/{id}/restore`|EDITOR 及以上|从回收站还原|

## 6\. 版本历史模块 `/documents/{id}/versions`

对应前端排期阶段三（李昊然：版本列表、diff 展示、回滚）。

|方法|路径|权限|请求/参数|响应|
|---|---|---|---|---|
|GET|`/api/v1/documents/{id}/versions`|空间成员|query `page`、`page_size`|PageResult of `VersionMeta`|
|GET|`/api/v1/documents/{id}/versions/{vid}`|空间成员|path `id`、`vid`|`DocumentContent`（该版本全量内容）|
|GET|`/api/v1/documents/{id}/versions/{vid}/diff`|空间成员|query `base`（对比基准版本号）|`DiffResult`|
|POST|`/api/v1/documents/{id}/versions/{vid}/rollback`|EDITOR 及以上|path|`DocumentContent`（回滚后生成新版本，不覆盖历史）|

**VersionMeta**

|字段|类型|
|---|---|
|`version`|number|
|`title`|string|
|`saved_by`|`UserBrief`|
|`saved_at`|string|
|`note`|string（保存备注，可选）|
|`size`|number（内容字节数）|

**DiffResult**：`{ base, target, format: "unified", diff: string }`（unified diff 文本，前端渲染用；结构化 diff 格式见 §12 待定事项）。

每次内容成功保存自动产生一个版本；自动保存版本与手动"保存版本"在列表中同等展示（`saved_by` 为触发者）。

## 7\. 评论模块 `/documents/{id}/comments`（P1）

对应前端排期阶段三（赵锐泽：文档内评论、评论线程、@提及）。

|方法|路径|权限|请求/参数|响应|
|---|---|---|---|---|
|GET|`/api/v1/documents/{id}/comments`|空间成员|query `resolved?`|`Comment[]`（按线程组织，整篇文档级）|
|POST|`/api/v1/documents/{id}/comments`|空间成员|body `CommentInput`|`Comment`|
|POST|`/api/v1/comments/{id}/replies`|空间成员|body `CommentInput`（无 anchor）|`Comment`|
|POST|`/api/v1/comments/{id}/resolve`|空间成员|\-|`Comment`|
|DELETE|`/api/v1/comments/{id}`|本人或空间 ADMIN|path|`204`|

**CommentInput**

|字段|类型|必填|说明|
|---|---|---|---|
|`anchor`|`CommentAnchor`|可选（旧数据兼容；新评论不写入）|历史文本锚点|
|`body`|string|是|评论内容（Markdown 子集，支持 @提及）|

**CommentAnchor**：`{ "type": "text", "start": number, "end": number }`。评论已改为**针对整篇文档**，新评论不再写锚点；该字段仅用于兼容历史数据，前端不再展示字符区间。

**Comment**：`id`、`doc_id`、`anchor`、`body`、`author: UserBrief`、`replies: Comment[]`、`resolved: boolean`、`created_at`。

## 8\. 媒体模块 `/media`（P1）

对应郭浩宇：图片/视频上传、文件附件、编辑器媒体块渲染。

|方法|路径|权限|请求/参数|响应|
|---|---|---|---|---|
|POST|`/api/v1/media`|登录|multipart `file`，form `purpose: avatar | doc-image | doc-file`、`doc_id?`|`MediaMeta`|
|GET|`/api/v1/media/{key}`|按空间权限|path `key`|二进制流（或 302 到签名 URL）；浏览器原生请求可用 `kb_access_token` Cookie|

**MediaMeta**：`key`、`url`（访问地址）、`file_name`、`size`、`mime`、`created_at`。

限制：单文件 ≤ 20MB；图片自动压缩与多尺寸缩略图由服务端处理（待定）。文档中引用的媒体以 `url` 插入 Markdown。

## 9\. 搜索模块 `/search`（P1）

|方法|路径|权限|请求/参数|响应|
|---|---|---|---|---|
|GET|`/api/v1/search`|登录|query `q`、`space_id?`、`page`、`page_size`|PageResult of `SearchHit`|

**SearchHit**：`doc_id`、`space_id`、`doc_title`、`snippet`（含高亮标签的片段）、`updated_at`。仅搜索当前用户有权限的空间。

## 10\. 实时协作 WebSocket（P2）

对应郭浩宇阶段三：Y\.js 协同编辑集成；若时间紧张降级为"乐观锁 \+ 手动刷新"（即 §5\.2 PATCH）。

- 端点：`/api/v1/ws/documents/{id}?ticket=<一次性票据>`

- 票据：`POST /api/v1/ws/ticket` body `{ doc_id }` → `{ ticket, expires_in: 30 }`，30 秒内有效，仅可使用一次。

- 协议：y\-websocket 兼容（room = `documents/{id}`），Y.Text 名为 `markdown`；服务端广播 Yjs 更新与 awareness（在线状态），每 30 秒把文本回写为一个协作版本。

- 权限：连接建立时校验票据与空间角色，EDITOR 及以上才可加入；VIEWER 只能通过 REST 读取。

## 11\. 数据模型与枚举汇总（TypeScript）

```TypeScript
type SpaceRole = 'OWNER' | 'ADMIN' | 'EDITOR' | 'VIEWER';

interface UserBrief { id: string; name: string; avatar_url: string }

interface User extends UserBrief {
  email: string;
  totp_enabled: boolean;
  is_site_admin: boolean;
  created_at: string;
}

interface Space {
  id: string; name: string; description: string;
  owner_id: string; my_role: SpaceRole; doc_count: number;
  is_public: boolean; public_slug: string | null;
  created_at: string; updated_at: string;
}

interface DocumentMeta {
  id: string; space_id: string; parent_id: string | null;
  title: string; format: 'markdown'; revision: number;
  sort_order: number;
  created_by: UserBrief; updated_by: UserBrief;
  created_at: string; updated_at: string;
}

interface DocumentContent extends DocumentMeta {
  content: string;
}

interface ShareLink {
  token: string;
  url: string;
  resource_type: 'document' | 'space';
  resource_id: string;
  created_at: string;
}

interface PublicSpaceSummary {
  token: string; slug: string; space_id: string; name: string; description: string;
  doc_count: number; updated_at: string;
}

interface SiteSettings {
  site_name: string; site_short_name: string; site_subtitle: string;
  site_description: string; logo_url: string;
  creator_name: string; creator_url: string; footer_text: string;
  contact_email: string; allow_registration: boolean; updated_at: string;
}

interface AdminUser {
  id: string; email: string; name: string; avatar_url: string;
  totp_enabled: boolean; is_disabled: boolean; is_site_admin: boolean;
  created_at: string;
}

interface AuditLog {
  id: string; space_id: string;
  actor: UserBrief;
  action: string; target_type: string; target_id: string | null;
  details: Record<string, unknown> | null;
  created_at: string;
}

```

## 12\. 待定事项（实现前需确认）

1. **Milkdown ↔ 存储映射**：文档以全量 Markdown 存储，还是分块（chunk）存储？PATCH `ops` 的偏移粒度取决于此——郭浩宇需在阶段一结束前确认（对应总览阻塞项）。

2. **refresh\_token 载体**：body 返回 \+ 前端 localStorage，还是 httpOnly Cookie；影响 `refresh` 接口的 CORS 与凭证配置。

3. **diff 展示格式**：unified diff 文本是否够用，还是需要结构化块级 diff。

4. **评论锚点**：文本区间 vs 块 ID，需结合 Milkdown 节点结构确定。

5. **邮箱验证与找回密码**：是否 v1 必须（需要邮件服务）。

6. **文档树形目录、公开分享、操作审计**：P2 已实现，见 §13；后续可扩展分享有效期、审计导出与树形排序策略。

## 13\. 公开分享与操作审计（P2）

### 13\.1 公开分享

|方法|路径|权限|请求/参数|响应|
|---|---|---|---|---|
|POST|`/api/v1/documents/{id}/share`|EDITOR 及以上|path `id`|`ShareLink`（已存在则复用）|
|DELETE|`/api/v1/documents/{id}/share`|EDITOR 及以上|path `id`|`204`（撤销文档分享）|
|POST|`/api/v1/spaces/{id}/share`|OWNER/ADMIN|path `id`|`ShareLink`（已存在则复用）|
|DELETE|`/api/v1/spaces/{id}/share`|OWNER/ADMIN|path `id`|`204`（撤销空间分享）|
|GET|`/api/v1/public/documents/{token}`|公开|path `token`|`{ document: DocumentMeta, content: DocumentContent }`|
|GET|`/api/v1/public/spaces`|公开|query `page`、`page_size`|PageResult of `PublicSpaceSummary`（首页探索）|
|GET|`/api/v1/public/spaces/{slug}`|公开|path `slug`（也兼容旧 share token）|`{ space: Space, documents: DocumentMeta[] }`|
|GET|`/api/v1/public/spaces/{slug}/documents/{doc_id}`|公开|path|`{ document, content }`|

`ShareLink`：`{ token, url, resource_type: "document" | "space", resource_id, created_at }`。前端分享页地址为 `/share/d/{token}` 与 `/share/s/{token}`；公开接口只读，撤销后返回 404。

### 13\.2 操作审计

|方法|路径|权限|请求/参数|响应|
|---|---|---|---|---|
|GET|`/api/v1/spaces/{id}/audit`|OWNER/ADMIN|query `page`、`page_size`|PageResult of `AuditLog`|

`AuditLog`：`{ id, space_id, actor: UserBrief, action, target_type, target_id, details, created_at }`。记录的动作包括 `document.delete`、`document.restore`、`version.rollback`、`member.add`、`member.update`、`member.remove`、`space.update`、`share.create`、`share.revoke`。

## 14\. 站点身份与账号管理（P2）

### 14\.1 两级权限

- **站点管理员**（`users.is_site_admin = true`）：可修改站点身份、管理全部账号、分配/取消管理员，创建账号，导入 Excel。
- **普通用户**：使用空间与文档功能，不能访问 `/api/v1/site` 的写接口或 `/api/v1/admin/*`。
- 首个注册用户自动成为站点管理员；系统始终至少保留一个可用的站点管理员。

### 14\.2 站点身份

|方法|路径|权限|请求/参数|响应|
|---|---|---|---|---|
|GET|`/api/v1/site`|公开|\-|`SiteSettings`|
|PATCH|`/api/v1/site`|站点管理员|`UpdateSiteSettingsInput`|`SiteSettings`|

权限组是**全局用户组**，由站点管理员在系统管理中维护；空间管理员在空间上给组授予 READ / WRITE / MANAGE。映射为：`READ -> VIEWER`、`WRITE -> EDITOR`、`MANAGE -> ADMIN`，最终空间角色取直接成员角色与所有组授权的较高者。界面统一显示为「只读 / 读写 / 管理」。

`SpacePublic`：`is_public`、`slug`、`url`。公开地址形如 `/p/{slug}`，不需要登录即可访问；关闭后立即失效。

`SiteSettings`：`site_name`、`site_short_name`、`site_subtitle`、`site_description`、`logo_url`、`creator_name`、`creator_url`、`footer_text`、`contact_email`、`allow_registration`、`updated_at`。前端布局、页面标题、分享页与 SEO 元信息统一读取该配置。

### 14\.3 账号管理

|方法|路径|权限|请求/参数|响应|
|---|---|---|---|---|
|GET|`/api/v1/admin/users`|站点管理员|query `q?`、`page`、`page_size`|PageResult of `AdminUser`|
|POST|`/api/v1/admin/users`|站点管理员|`{ email, name, password?, is_site_admin? }`|`{ user: AdminUser, temporary_password? }`|
|PATCH|`/api/v1/admin/users/{id}`|站点管理员|`{ name?, is_disabled?, is_site_admin? }`|`AdminUser`|
|POST|`/api/v1/admin/users/{id}/reset-password`|站点管理员|\-|`{ password }`（临时密码只返回一次）|
|POST|`/api/v1/admin/users/{id}/totp/disable`|站点管理员|\-|`AdminUser`（强制关闭该账号两步验证并使其重新登录）|
|POST|`/api/v1/admin/users/import`|站点管理员|multipart `file`（.xlsx / .xls）|`{ created, skipped, errors, temporary_passwords }`|

`AdminUser`：`id`、`email`、`name`、`avatar_url`、`totp_enabled`、`is_disabled`、`is_site_admin`、`created_at`。

Excel 列顺序：`email | name | password（可选） | is_site_admin（可选）`；第一行可为表头（email / 邮箱）。空密码会生成临时密码并在响应中返回一次。单次最多导入 1000 行。

`allow_registration = false` 时，公开注册返回 `403 FORBIDDEN`，账号只能由站点管理员手工创建或 Excel 导入。
