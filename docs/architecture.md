# 架构设计

本文描述「类语雀知识库」的整体架构：系统目标、后端分层、关键流程、数据模型、多数据库策略、横切关注点和演进路线。

> **当前阶段说明**：仓库处于 **P0/P1/P2 已实现阶段**。已实现：Rust workspace、配置加载、多数据库连接、迁移、统一错误模型、请求 ID / 日志 / 超时 / CORS 中间件、健康检查、15 张表及 SeaORM 实体，以及认证、用户、空间、文档、版本、评论、媒体、搜索接口；前端提供登录注册、空间与成员、Milkdown 编辑、版本、评论、搜索与账号设置页面。P2（Yjs 实时协作、公开分享、操作审计、树形目录、站点身份与账号管理）已实现。**产品范围与优先级以 [`prd.md`](prd.md) 为准，接口路径、字段与错误码以 [`api.md`](api.md) 为准**；源码是最终事实来源。

## 目录

- [目标与非目标](#目标与非目标)
- [能力矩阵](#能力矩阵)
- [系统总览](#系统总览)
- [后端分层架构](#后端分层架构)
- [关键流程](#关键流程)
- [数据模型](#数据模型)
- [多数据库策略](#多数据库策略)
- [横切关注点](#横切关注点)
- [非功能设计](#非功能设计)
- [演进路线图](#演进路线图)
- [术语表](#术语表)

## 目标与非目标

### 目标

1. **类语雀的核心体验**：空间 → 文档 → 历史版本，Markdown 所见即所得，权限按空间粒度控制；P2 已支持树形目录与拖拽排序。
2. **多人协作可用**：同一文档多人编辑不互相覆盖（乐观锁 + 版本快照）。冲突按契约返回 409，并携带服务端最新版本号，由前端提示刷新或合并。
3. **面向新人的工程样板**：目录边界清晰、注释中文、文档与代码同步，Rust 初学者能读懂并上手修改。
4. **部署简单**：一个二进制 + 一个数据库即可运行；本地可用 Docker 或 SQLite 零依赖启动。
5. **契约与模型先行**：产品范围以 [`prd.md`](prd.md) 为基线，数据库模型与 API 契约在开发前定稿，变更需前后端双方会签。
6. **数据库可迁移**：同一份代码支持 PostgreSQL / MySQL / SQLite，不绑定云厂商。

### 非目标（当前阶段明确不做）

| 非目标 | 原因 / 后续安排 |
| --- | --- |
| 非 Markdown 的富文本 / 块存储 | v1 统一 Markdown（`documents.format = markdown`） |
| 私有化部署、多租户管理后台 | PRD §3.4 明确 v1 不做 |
| 第三方账号登录（GitHub 等）、Webhook | PRD §3.4 明确 v1 不做 |
| AI 辅助写作、文档翻译 | PRD §3.4 明确 v1 不做 |
| 微服务拆分 | 初期单体足够（PRD 允许初期单体，保留拆分边界） |
| 独立全文搜索引擎（Elasticsearch 等） | P1 先用数据库 `LIKE` / 分词方案，够用再升级 |
| 移动端 App | 响应式 Web 优先 |
| 完整 CD 流水线 | 当前只有 CI，部署拓扑在「非功能设计」中给出规划 |

## 能力矩阵

优先级沿用 [`prd.md`](prd.md) §3：**P0**＝MVP 必须完成；**P1**＝MVP 后第一轮迭代；**P2**＝增强，视进度排期。「当前状态」描述本仓库实现进度。

| 能力 | 说明 | 优先级 | 当前状态 |
| --- | --- | --- | --- |
| 邮箱注册 / 登录 / 登出 | 邮箱 + 密码，argon2 散列 | P0 | ✅ 已实现 |
| TOTP 两步验证 | 登录挑战（一次性 `challenge_id`），可绑定 / 解绑 | P0 | ✅ 已实现 |
| 刷新令牌轮换 | 只存 SHA-256，轮换时旧令牌立即吊销 | P0 | ✅ 已实现 |
| 修改密码使其他登录态失效 | `token_version + 1` | P0 | ✅ 已实现 |
| 个人资料 | 昵称、头像 | P0 | ✅ 已实现 |
| 知识空间 | 创建 / 重命名 / 改描述 / 删除（文档一并删除） | P0 | ✅ 已实现 |
| 空间成员与角色 | `OWNER` / `ADMIN` / `EDITOR` / `VIEWER`，邀请 / 移除 / 变更 | P0 | ✅ 已实现 |
| 空间文档列表 | v1 平铺，不做目录 | P0 | ✅ 已实现 |
| 文档 CRUD | Markdown 全量内容，同空间标题唯一，软删除 | P0 | ✅ 已实现 |
| Markdown 编辑器 | Milkdown，全量 Markdown 与常用块 | P0 | ✅ 已接入 |
| 内容读写与乐观锁 | `GET` / `PUT` / `PATCH`，`base_rev` 冲突返回 409 | P0 | ✅ 已实现 |
| 自动保存 + 手动保存 | 自动保存只更新正文，手动保存生成版本 | P0 | ✅ 已实现 |
| 历史版本 | 列表、查看、diff、回滚 | P0 | ✅ 已实现 |
| 权限控制 | 服务端按空间角色鉴权，不可见资源返回 404 | P0 | ✅ 已实现 |
| 健康检查 | `/healthz`、`/readyz` | P0 | **已实现** |
| 回收站 | 软删除 P0；列表、还原与 30 天清理 P1 | P0 / P1 | ✅ 已实现 |
| 评论 | 文档内评论、线程、回复、@提及、标记已解决 | P1 | ✅ 评论/线程/回复/解决；@提及 UI 待补 |
| 媒体附件 | 图片 / 视频 / 文件上传（单文件 ≤ 20MB），编辑器媒体块 | P1 | ✅ 已实现 |
| 全文搜索 | 标题 + 正文，高亮片段 | P1 | ✅ 已实现 |
| 回收站界面 | 空间级回收站列表与还原操作 | P1 | ✅ 已实现 |
| 限流 | 登录 / 注册防爆破 | P1 | ✅ 内存限流 |
| 实时协作 | Yjs 协同编辑与在线状态感知 | P2 | ✅ WebSocket + awareness；Milkdown 富文本视图融合待后续 |
| 公开分享 | 文档 / 空间只读公开链接；知识库公开开关与 `/p/{slug}` 地址 | P2 | ✅ 已实现 |
| 操作审计 | 删除、回滚、成员变更留痕 | P2 | ✅ 已实现 |
| 树形目录 | `documents.parent_id` 自关联与拖拽排序 | P2 | ✅ 已实现 |
| 站点身份自定义 | 站点名称、Logo、描述、创建者、页脚 | P2 | ✅ 已实现 |
| 两级账号权限 | 站点管理员 / 普通用户；账号管理与注册开关 | P2 | ✅ 已实现 |
| 全局用户组 | 站点级全局组 + 空间 READ/WRITE/MANAGE 授权（POSIX 风格） | P2 | ✅ 已实现 |
| Markdown / Word 导入 | `.md` / `.markdown` / `.txt` / `.docx` 导入为文档 | P2 | ✅ 已实现 |
| 知识库 ZIP 导出 | README + 每篇文档 Markdown 打包 | P2 | ✅ 已实现 |
| Excel 批量导入 | 管理员批量创建账号 | P2 | ✅ 已实现 |

## 系统总览

```mermaid
flowchart LR
    subgraph Browser["浏览器"]
        UI["Nuxt 4 + Vue 3 页面"]
        Editor["Milkdown Markdown 编辑器"]
    end

    subgraph Web["apps/web（Nuxt 运行时）"]
        Composables["composables / pages"]
        Adapters["interface-adapters<br/>controller · presenter · mapper"]
        AppLayer["application<br/>use-cases · ports"]
        Domain["domain<br/>entities · repositories"]
        InfraWeb["infrastructure<br/>http · markdown · persistence"]
    end

    subgraph Server["apps/server（Rust / Axum）"]
        Router["routes<br/>/api/v1 · /healthz · /readyz"]
        Service["service"]
        Repo["repository"]
        Entity["entities（SeaORM）"]
        Core["config · db · error · state · telemetry"]
    end

    subgraph Data["数据库"]
        PG[("PostgreSQL 17")]
        MySQL[("MySQL 8.4")]
        SQLite[("SQLite")]
    end

    UI --> Composables --> Adapters --> AppLayer --> Domain
    InfraWeb -.实现端口.-> AppLayer
    Editor --> UI
    Adapters -->|"HTTP /api/v1"| Router
    Router --> Service --> Repo --> Entity
    Entity -->|"SeaORM / sqlx"| PG
    Entity -->|"SeaORM / sqlx"| MySQL
    Entity -->|"SeaORM / sqlx"| SQLite
    Core --- Router
    Core --- Repo
```

要点：

- 前端沿用既有 Clean Architecture 四层（详见 [`apps/web/docs/architecture/clean-architecture.md`](../apps/web/docs/architecture/clean-architecture.md)），后端采用对应的「api → service → repository → entity」分层。
- 前后端通过 HTTP JSON 通信，接口统一挂在 `/api/v1` 下；健康检查不带版本前缀，便于网关直接探测。
- 数据库方言由 `DATABASE_URL` 的 scheme 决定，代码不感知具体数据库。

## 后端分层架构

### 分层与职责

```mermaid
flowchart TD
    A["routes（API 层）<br/>路由 · 参数解析 · DTO · 响应组装"]
    B["service（业务层）<br/>用例编排 · 事务 · 权限判定 · 领域规则"]
    C["repository（数据访问层）<br/>查询构造 · 分页 · 条件更新"]
    D["entities（SeaORM 实体）<br/>表结构映射 · 关系定义"]
    E["infrastructure<br/>config · db · error · state · telemetry"]
    F["业务错误 AppError"]

    A --> B --> C --> D
    A --> F
    B --> F
    C --> F
    E -.提供.-> A
    E -.提供.-> B
    E -.提供.-> C
```

| 层 | 目录 | 职责 | 禁止 |
| --- | --- | --- | --- |
| API 层 | `apps/server/src/routes/` | 解析请求、校验入参、调用 service、组装 DTO 响应、映射错误 | 写 SQL、写业务规则、直接返回实体 |
| 业务层 | `apps/server/src/service/` | 用例编排、事务边界、权限判定、乐观锁重试 | 感知 HTTP 类型、直接拼 SQL |
| 数据访问层 | `apps/server/src/repository/` | 查询条件、分页、条件更新（`WHERE revision = ?`） | 做权限判断、返回 HTTP 错误 |
| 实体层 | `apps/server/src/entities/` | 与迁移表一一对应，只描述结构 | 业务逻辑、外部 IO |
| 基础设施 | `config` / `db` / `error` / `state` / `telemetry` | 配置、连接池、错误模型、共享状态、日志 | 依赖业务模块 |

依赖方向只能自上而下：`routes → service → repository → entities`。基础设施可被任意层使用，但基础设施不得反向依赖业务层。

### 目录现状

```text
apps/server/src/
├── main.rs          # 入口：dotenvy 加载 .env → AppConfig → run()
├── lib.rs           # 启动流程：日志 → 连库 → 迁移 → 监听 → 优雅停机
├── app.rs           # Router 装配 + 中间件层（Trace / RequestId / Timeout / CORS）
├── config.rs        # 环境变量 → AppConfig
├── db.rs            # 连接池、迁移执行、内存 SQLite 判定
├── error.rs         # AppError → HTTP 状态码 + 稳定错误码
├── state.rs         # AppState { db, config }，Clone 共享
├── telemetry.rs     # tracing_subscriber 初始化
├── routes/
│   ├── mod.rs       # /api/v1 路由挂载 + 统一 404
│   └── health.rs    # /healthz、/readyz
├── routes/
│   ├── auth.rs users.rs spaces.rs documents.rs
│   ├── comments.rs media.rs search.rs
│   └── health.rs
├── service/         # 认证、空间、文档、版本、评论、媒体、搜索用例
├── repository/      # 可复用查询（按模块逐步下沉）
└── entities/        # 12 张表的 SeaORM 实体
```

新增模块时在 `routes/mod.rs` 的 `api_router()` 中挂载，并保持 `routes → service → repository → entities` 的依赖方向。

### 为什么这样分

- **API 层薄**：同一套业务可能被 HTTP、CLI、后台任务复用，业务规则不应该和 `axum::Json` 绑死。
- **service 管事务**：一次「保存文档」包含更新 `documents` + 插入 `document_versions`，必须在同一事务内完成，事务边界属于业务层。
- **repository 管方言**：三种数据库的差异（部分索引、`RETURNING`、`ON CONFLICT`）集中在数据访问层，service 只表达意图。
- **实体只映射结构**：SeaORM `Model` 是数据库记录的镜像，不直接暴露给前端，避免字段泄漏和耦合。

## 关键流程

以下时序图对应**已实现流程**：认证、文档与权限的 service / route 均已落地，表结构由迁移创建。

### 注册 / 登录（含 TOTP 登录挑战）

```mermaid
sequenceDiagram
    autonumber
    participant C as 客户端
    participant API as API 层
    participant S as AuthService
    participant DB as 数据库

    Note over C,DB: 注册
    C->>API: POST /api/v1/auth/register {email, password, name}
    API->>S: register(email, password, name)
    S->>DB: 查 users.email 是否已存在
    alt 邮箱已存在
        S-->>API: AppError::Conflict
        API-->>C: 409 {"error":{"code":"CONFLICT",...}}
    else 可注册
        S->>S: argon2 散列密码，生成雪花 ID
        S->>DB: INSERT users（totp_enabled=false, token_version=0）
        S->>DB: INSERT refresh_tokens（token_hash=SHA-256）
        S-->>API: User + access_token + refresh_token
        API-->>C: 201 {user, access_token, refresh_token, token_type, expires_in}
    end

    Note over C,DB: 登录（未绑定 TOTP）
    C->>API: POST /api/v1/auth/login {email, password}
    API->>S: login(...)
    S->>DB: SELECT users WHERE email=?
    S->>S: argon2 verify；检查 is_disabled
    S->>DB: INSERT refresh_tokens
    S-->>C: 200 {user, access_token, refresh_token, token_type, expires_in}

    Note over C,DB: 登录（已绑定 TOTP）
    C->>API: POST /api/v1/auth/login {email, password}
    S->>DB: 校验密码通过，发现 totp_enabled=true
    S->>DB: INSERT login_challenges（id, user_id, expires_at, 5 分钟）
    S-->>C: 401 {"error":{"code":"TWO_FACTOR_REQUIRED","details":{"challenge_id":"..."}}}（不签发令牌）
    C->>API: POST /api/v1/auth/login/2fa {challenge_id, code}
    API->>S: verify_totp(...)
    S->>DB: SELECT login_challenges，校验未过期、未消费
    S->>S: 用 users.totp_secret 校验 6 位码（允许 ±1 时间窗）
    S->>DB: UPDATE login_challenges SET consumed_at=now（一次性）
    S->>DB: INSERT refresh_tokens
    S-->>C: 200 {user, access_token, refresh_token, token_type, expires_in}
```

设计要点：

- 登录挑战在数据库中只有 `id`、`user_id`、`expires_at`、`consumed_at`，**一次性**且**短时有效**；验证失败不签发任何令牌。
- 登录成功返回 `AuthTokens`（`access_token`、`refresh_token`、`token_type`、`expires_in`）与 `User`；访问令牌 2 小时有效，刷新令牌 30 天有效（见 [`api.md`](api.md) §1.2、§2）。
- `users.is_disabled` 为 `true` 时拒绝登录，已签发的访问令牌也应在鉴权中间件中失效。
- TOTP 密钥 `users.totp_secret` 由应用层用 AES-256-GCM 加密后存储（明文绝不落库），加密口令来自 `APP_TOTP_KEY`（见 [`development.md`](development.md)）。
- 密码只存 argon2 编码串，比较使用恒定时间校验。

### 刷新令牌轮换

```mermaid
sequenceDiagram
    autonumber
    participant C as 客户端
    participant API as API 层
    participant S as AuthService
    participant DB as 数据库

    C->>API: POST /api/v1/auth/refresh {refresh_token}
    API->>S: rotate(refresh_token)
    S->>S: SHA-256(refresh_token) → token_hash
    S->>DB: SELECT refresh_tokens WHERE token_hash=?
    alt 不存在 / 已吊销 / 已过期
        S-->>C: 401 {"error":{"code":"UNAUTHORIZED"}}
    else 有效
        S->>DB: UPDATE refresh_tokens SET revoked_at=now（旧令牌立即失效）
        S->>DB: INSERT refresh_tokens（新令牌，新 hash）
        S->>S: 签发新 access_token（含 user_id、token_version）
        S-->>C: 200 {access_token, refresh_token, token_type, expires_in}
    end
```

安全策略：

- 数据库**只存 refresh token 的 SHA-256 十六进制摘要**（`token_hash` 唯一索引），泄露数据库也无法直接使用令牌。
- 每次刷新都**吊销旧令牌并签发新令牌**（rotation）；旧令牌再次使用视为重放，可撤销该用户全部令牌（后续安全增强）。
- 访问令牌携带 `token_version`，与 `users.token_version` 比对；用户改密码时 `token_version + 1`，此前所有访问令牌立即失效。
- 登出 = 吊销当前 refresh token（`revoked_at = now`）；「登出所有设备」= 吊销该用户全部 refresh token。

### 文档保存与乐观锁

```mermaid
sequenceDiagram
    autonumber
    participant C as 客户端
    participant API as API 层
    participant S as DocumentService
    participant DB as 数据库

    C->>API: PATCH /api/v1/documents/{id}/content {base_rev: 7, ops: [...]}
    API->>S: patch_content(actor, base_rev, ops)
    S->>DB: SELECT space_members 判定 EDITOR 及以上
    alt 无权限
        S-->>C: 404 NOT_FOUND（不可见）/ 403 FORBIDDEN（角色不足）
    end
    S->>DB: BEGIN
    S->>DB: UPDATE documents SET content=?, revision=revision+1, updated_by=?, updated_at=now<br/>WHERE id=? AND space_id=? AND deleted_at IS NULL AND revision=?
    alt 影响行数 = 0
        S->>DB: ROLLBACK
        S->>DB: SELECT revision FROM documents WHERE id=?（事务外读取最新版本号）
        S-->>C: 409 {"error":{"code":"CONFLICT","details":{"revision":8}}}
    else 更新成功（revision 变为 8）
        S->>DB: INSERT document_versions（doc_id, version=8, title, content, size_bytes, saved_by, note）
        S->>DB: COMMIT
        S-->>C: 200 {revision: 8}
    end
```

设计要点：

- **条件更新是乐观锁的核心**：`WHERE revision = ?` 与 `revision = revision + 1` 在一条 SQL 内完成，影响行数为 0 即版本冲突，返回 `409 CONFLICT`，`details.revision` 携带服务端最新版本号（见 [`api.md`](api.md) §5.2）。
- **全量保存走 PUT**：`PUT /documents/{id}/content` 按契约只接收 `{ content }`，返回 `DocumentContent`，适合整篇覆盖；需要冲突检测的自动保存 / 手动保存走 `PATCH`，携带 `base_rev` 与 `ops`。
- 冲突处理：契约只要求返回 409，是否自动合并由前端决定；v1 先提示「文档已更新」，提供重新加载（丢弃本地）或手动合并。
- 正文更新与版本快照在**同一事务**；`create_version` 默认 `true`，自动保存 / 协作回写传 `false` 只更新正文与 `revision`，手动保存生成可回滚版本。
- `PATCH` 的字符偏移基于 UTF-8 字符串，与 Milkdown 序列化输出对齐（见 [`api.md`](api.md) §5.2、§12）。
- `size_bytes` 存内容 UTF-8 字节数，对应 `VersionMeta.size`，供版本列表展示，避免列表接口读取 `content` 大字段。

### 历史版本快照与回滚

```mermaid
sequenceDiagram
    autonumber
    participant C as 客户端
    participant API as API 层
    participant S as DocumentService
    participant DB as 数据库

    C->>API: GET /api/v1/documents/{id}/versions?page=1&page_size=20
    API->>DB: SELECT id, version, title, size_bytes, saved_by, saved_at, note<br/>FROM document_versions WHERE doc_id=? ORDER BY version DESC LIMIT/OFFSET
    API-->>C: 200 {items: [VersionMeta], page, page_size, total}

    C->>API: GET /api/v1/documents/{id}/versions/{vid}
    API->>DB: SELECT * FROM document_versions WHERE doc_id=? AND version=?
    API-->>C: 200 DocumentContent（该版本全量内容）

    C->>API: GET /api/v1/documents/{id}/versions/{vid}/diff?base=5
    API->>DB: SELECT document_versions（base 与 vid 两个快照）
    API-->>C: 200 {base, target, format: "unified", diff}

    C->>API: POST /api/v1/documents/{id}/versions/{vid}/rollback
    S->>DB: SELECT document_versions（目标快照）
    S->>DB: BEGIN
    S->>DB: UPDATE documents SET title/content = 快照值, revision = revision + 1
    S->>DB: INSERT document_versions（新版本号 = 新 revision，note="回滚到 v5"）
    S->>DB: COMMIT
    S-->>C: 200 DocumentContent（回滚后的新版本）
```

设计要点：

- **回滚不覆盖历史**：回滚会生成一个新版本（`version = 当前 revision + 1`），原来的 v5 以及被回滚掉的内容都仍在版本列表里，随时可以再回滚回去。
- 版本详情、diff、回滚都使用路径参数 `{vid}`，回滚请求无 body（见 [`api.md`](api.md) §6）。
- `uniq_document_versions_doc_version` 唯一索引保证同一文档的版本号不重复。
- 版本列表接口不返回 `content`，避免大字段拖慢分页；详情接口才返回全文。`VersionMeta.size` 对应数据库 `size_bytes`。
- 版本保留策略：后续工程计划「每个文档保留最近 N 个版本 + 每天保留一个自动快照」，由后台任务清理。

### 权限判定

```mermaid
flowchart TD
    A["请求进入（已鉴权，actor = 当前用户）"] --> B{"是否空间成员？<br/>space_members(space_id, user_id)"}
    B -->|否| C["404 NOT_FOUND（不暴露资源存在性）"]
    B -->|是| D{"读取 role"}
    D -->|"VIEWER"| E["只读：列出/查看文档、查看版本"]
    D -->|"EDITOR"| F["读 + 创建/编辑/删除文档（软删除）、回滚版本"]
    D -->|"ADMIN"| G["EDITOR 权限 + 管理成员（不能移除/降级 OWNER）"]
    D -->|"OWNER"| H["全部权限：空间设置、移除成员、删除空间"]
    E --> I{"操作所需权限是否满足？"}
    F --> I
    G --> I
    H --> I
    I -->|是| J["执行操作"]
    I -->|否| K["403 FORBIDDEN（已是成员，角色不足）"]
```

角色矩阵：

| 操作 | OWNER | ADMIN | EDITOR | VIEWER |
| --- | --- | --- | --- | --- |
| 查看空间 / 文档 / 版本 | ✅ | ✅ | ✅ | ✅ |
| 创建 / 编辑文档 | ✅ | ✅ | ✅ | ❌ |
| 删除文档（进回收站） | ✅ | ✅ | ✅ | ❌ |
| 回滚版本 | ✅ | ✅ | ✅ | ❌ |
| 管理成员（增删改角色） | ✅ | ✅（不能动 OWNER） | ❌ | ❌ |
| 修改空间设置 / 删除空间 | ✅ | ❌ | ❌ | ❌ |

> 修改空间设置仅 OWNER 可执行，与 PRD §2、[`api.md`](api.md) §4 的权限矩阵及接口表一致。

实现约定：

- 权限判定**只在服务端**执行，前端隐藏按钮只是体验优化，不构成安全边界。
- 每个空间在创建时自动写入一条 `space_members(role = 'OWNER')`，与 `spaces.owner_id` 保持一致。
- 非空间成员访问空间内资源返回 `404 NOT_FOUND`，不暴露资源存在性（PRD §3.1.5）；已是成员但角色不足返回 `403 FORBIDDEN`。未登录 / 令牌失效返回 `401 UNAUTHORIZED`。

## 数据模型

### ER 关系

```mermaid
erDiagram
    users ||--o{ refresh_tokens : "拥有"
    users ||--o{ login_challenges : "发起"
    users ||--o{ spaces : "创建（owner_id）"
    users ||--o{ space_members : "加入"
    users ||--o{ documents : "创建/更新（created_by/updated_by）"
    users ||--o{ document_versions : "保存（saved_by）"
    spaces ||--o{ space_members : "包含成员"
    spaces ||--o{ documents : "包含文档"
    documents ||--o{ documents : "父子目录（parent_id）"
    documents ||--o{ document_versions : "拥有版本"
    users ||--o{ comments : "发表"
    users ||--o{ media : "上传"
    users ||--o{ share_links : "创建分享"
    users ||--o{ audit_logs : "触发审计"
    documents ||--o{ comments : "拥有评论"
    documents ||--o{ media : "关联媒体"
    documents ||--o{ share_links : "分享"
    spaces ||--o{ share_links : "分享"
    spaces ||--o{ audit_logs : "记录审计"

    users {
        bigint id PK
        boolean is_site_admin "站点管理员"
        varchar email UK
        varchar password_hash
        varchar name
        varchar avatar_url
        varchar totp_secret "nullable, 加密存储"
        boolean totp_enabled
        boolean is_disabled
        int token_version
        timestamptz created_at
        timestamptz updated_at
    }
    refresh_tokens {
        bigint id PK
        bigint user_id FK
        char token_hash UK "SHA-256"
        varchar user_agent
        timestamptz expires_at
        timestamptz revoked_at "nullable"
        timestamptz created_at
    }
    login_challenges {
        bigint id PK "即 challenge_id"
        bigint user_id FK
        timestamptz expires_at
        timestamptz consumed_at "nullable"
        timestamptz created_at
    }
    spaces {
        bigint id PK
        varchar name
        varchar description
        bigint owner_id FK
        timestamptz created_at
        timestamptz updated_at
    }
    space_members {
        bigint space_id PK,FK
        bigint user_id PK,FK
        varchar role "OWNER/ADMIN/EDITOR/VIEWER"
        timestamptz joined_at
    }
    documents {
        bigint id PK
        bigint space_id FK
        bigint parent_id FK "nullable, v2 目录树"
        varchar title
        varchar format "markdown"
        bigint revision "乐观锁"
        text content
        bigint created_by FK
        bigint updated_by FK
        timestamptz created_at
        timestamptz updated_at
        timestamptz deleted_at "nullable, 软删除"
        bigint sort_order "同级排序"
    }
    document_versions {
        bigint id PK
        bigint doc_id FK
        bigint version "与 revision 对应"
        varchar title
        text content
        varchar note "nullable"
        bigint size_bytes
        bigint saved_by FK
        timestamptz saved_at
    }
    comments {
        bigint id PK
        bigint doc_id FK
        bigint parent_id FK "nullable, 一级回复"
        int anchor_start "nullable"
        int anchor_end "nullable"
        text body
        bigint author_id FK
        boolean resolved
        timestamptz created_at
        timestamptz updated_at
    }
    media {
        varchar key PK
        bigint owner_id FK
        bigint doc_id FK "nullable"
        varchar purpose
        varchar file_name
        bigint size
        varchar mime
        timestamptz created_at
    }
    share_links {
        bigint id PK
        varchar token UK
        bigint doc_id FK "nullable"
        bigint space_id FK "nullable"
        bigint created_by FK
        timestamptz created_at
    }
    audit_logs {
        bigint id PK
        bigint space_id FK
        bigint actor_id FK
        varchar action
        varchar target_type
        bigint target_id "nullable"
        text details "nullable JSON"
        timestamptz created_at
    }
    site_settings {
        int id PK "固定为 1"
        varchar site_name
        varchar site_short_name
        varchar site_subtitle
        varchar site_description
        varchar logo_url
        varchar creator_name
        varchar creator_url
        varchar footer_text
        varchar contact_email
        boolean allow_registration
        timestamptz updated_at
    }
```

### 通用约定

- **主键**：统一 `bigint`，由**应用层生成雪花 ID**，`auto_increment = false`。理由：分布式与多数据库下不依赖自增序列；ID 本身不暴露业务量。接口层按 [`api.md`](api.md) 约定序列化为字符串。
- **时间**：统一 `timestamp_with_time_zone`（SeaORM `DateTimeWithTimeZone`），默认 `CURRENT_TIMESTAMP`；接口输出 ISO 8601 / RFC 3339（见 [`api.md`](api.md)）。
- **布尔**：`is_disabled`、`totp_enabled` 等使用数据库布尔类型，默认 `false`。
- **字符串长度**：邮箱 255、昵称 32、标题 255、角色 16、`token_hash` 64。业务层还需做二次校验，不依赖数据库长度约束。
- **软删除**：仅 `documents.deleted_at`；非空即进入回收站，保留 30 天。其余表物理删除（外键 `ON DELETE CASCADE` 或 `RESTRICT` 视业务而定）。

> **P2 已建表**：公开分享使用 `share_links`，操作审计使用 `audit_logs`；树形目录使用 `documents.parent_id` 与 `sort_order`。文档正文当前按 `documents.content` 全量 Markdown 存储，[`api.md`](api.md) §12 仍把「全量 vs 分块」列为待定项，若改为分块存储需同步调整迁移与 `PATCH ops` 的偏移语义。

### 表说明

#### 1. `users` — 用户账号

| 字段 | 类型 | 约束 | 说明 |
| --- | --- | --- | --- |
| `id` | bigint | PK | 雪花 ID |
| `email` | varchar(255) | NOT NULL, UNIQUE | 登录邮箱，全局唯一 |
| `password_hash` | varchar(255) | NOT NULL | argon2 编码串 |
| `name` | varchar(32) | NOT NULL | 昵称 |
| `avatar_url` | varchar(512) | NOT NULL, DEFAULT `''` | 头像地址 |
| `totp_secret` | varchar(255) | NULL | TOTP 密钥，应用层加密存储 |
| `totp_enabled` | boolean | NOT NULL, DEFAULT false | 是否启用两步验证 |
| `is_disabled` | boolean | NOT NULL, DEFAULT false | 封禁标记 |
| `token_version` | int | NOT NULL, DEFAULT 0 | 改密码时 +1，使旧令牌失效 |
| `is_site_admin` | boolean | NOT NULL, DEFAULT false | 站点管理员；可管理账号与站点身份 |
| `created_at` / `updated_at` | timestamptz | NOT NULL | 创建 / 更新时间 |

索引：`email` 唯一索引（由 `unique_key` 生成）。

#### 2. `refresh_tokens` — 刷新令牌

| 字段 | 类型 | 约束 | 说明 |
| --- | --- | --- | --- |
| `id` | bigint | PK | 雪花 ID |
| `user_id` | bigint | NOT NULL, FK → users.id, ON DELETE CASCADE | 所属用户 |
| `token_hash` | varchar(64) | NOT NULL, UNIQUE | 令牌 SHA-256 十六进制，不存明文 |
| `user_agent` | varchar(255) | NULL | 客户端 UA，用于设备列表 |
| `expires_at` | timestamptz | NOT NULL | 过期时间 |
| `revoked_at` | timestamptz | NULL | 吊销时间，非空即失效 |
| `created_at` | timestamptz | NOT NULL | 签发时间 |

索引：`token_hash` 唯一约束（迁移中的 `unique_key` 生成）、`idx_refresh_tokens_user_id`（查用户所有设备）。

#### 3. `login_challenges` — TOTP 登录挑战

| 字段 | 类型 | 约束 | 说明 |
| --- | --- | --- | --- |
| `id` | bigint | PK | 即接口中的 `challenge_id` |
| `user_id` | bigint | NOT NULL, FK → users.id, ON DELETE CASCADE | 发起挑战的用户 |
| `expires_at` | timestamptz | NOT NULL | 过期时间（建议 5 分钟） |
| `consumed_at` | timestamptz | NULL | 消费时间，一次性使用 |
| `created_at` | timestamptz | NOT NULL | 创建时间 |

索引：`idx_login_challenges_user_id`。过期记录由维护任务定期清理。

#### 4. `spaces` — 知识空间

| 字段 | 类型 | 约束 | 说明 |
| --- | --- | --- | --- |
| `id` | bigint | PK | 雪花 ID |
| `name` | varchar(128) | NOT NULL | 空间名称 |
| `description` | varchar(1024) | NOT NULL, DEFAULT `''` | 空间简介 |
| `owner_id` | bigint | NOT NULL, FK → users.id | 创建者（拥有者） |
| `created_at` / `updated_at` | timestamptz | NOT NULL | 时间戳 |

#### 5. `space_members` — 空间成员

| 字段 | 类型 | 约束 | 说明 |
| --- | --- | --- | --- |
| `space_id` | bigint | PK, FK → spaces.id, ON DELETE CASCADE | 空间 |
| `user_id` | bigint | PK, FK → users.id, ON DELETE CASCADE | 用户 |
| `role` | varchar(16) | NOT NULL, CHECK IN ('OWNER','ADMIN','EDITOR','VIEWER') | 角色 |
| `joined_at` | timestamptz | NOT NULL | 加入时间 |

联合主键 `(space_id, user_id)` 保证同一用户在同一空间只有一条记录；`idx_space_members_user_id` 支持「我加入的空间」列表。

#### 6. `documents` — 文档

| 字段 | 类型 | 约束 | 说明 |
| --- | --- | --- | --- |
| `id` | bigint | PK | 雪花 ID |
| `space_id` | bigint | NOT NULL, FK → spaces.id, ON DELETE CASCADE | 所属空间 |
| `parent_id` | bigint | NULL, FK → documents.id | 父文档，v1 全部为 NULL（根目录平铺），v2 目录树 |
| `title` | varchar(255) | NOT NULL | 标题，同空间活跃文档唯一 |
| `format` | varchar(16) | NOT NULL, DEFAULT `'markdown'` | 内容格式 |
| `revision` | bigint | NOT NULL, DEFAULT 0 | 内容版本号，乐观锁比较对象 |
| `content` | text | NOT NULL, DEFAULT `''` | 当前全量 Markdown |
| `created_by` / `updated_by` | bigint | NOT NULL, FK → users.id | 创建者 / 最后更新者 |
| `created_at` / `updated_at` | timestamptz | NOT NULL | 时间戳 |
| `deleted_at` | timestamptz | NULL | 软删除；非空即在回收站，保留 30 天 |
| `sort_order` | bigint | NOT NULL, DEFAULT 0 | 同一父节点下的排序值 |

索引：

- `idx_documents_space_id_deleted_at (space_id, deleted_at)`：空间文档列表（排除回收站）。
- `uniq_documents_space_title_active (space_id, title) WHERE deleted_at IS NULL`：同空间活跃标题唯一，回收站中的文档不占位。
- 外键：`space_id`（CASCADE）、`parent_id`（自关联）、`created_by`、`updated_by`。

#### 7. `document_versions` — 文档历史版本

| 字段 | 类型 | 约束 | 说明 |
| --- | --- | --- | --- |
| `id` | bigint | PK | 雪花 ID |
| `doc_id` | bigint | NOT NULL, FK → documents.id, ON DELETE CASCADE | 所属文档 |
| `version` | bigint | NOT NULL | 与 `documents.revision` 对应 |
| `title` | varchar(255) | NOT NULL | 快照标题 |
| `content` | text | NOT NULL | 快照全文 |
| `note` | varchar(255) | NULL | 保存备注，可选 |
| `size_bytes` | bigint | NOT NULL | 内容字节数，列表展示用 |
| `saved_by` | bigint | NOT NULL, FK → users.id | 保存人 |
| `saved_at` | timestamptz | NOT NULL | 保存时间 |

索引：`uniq_document_versions_doc_version (doc_id, version)` 唯一，保证版本号不重复。

#### 8. `comments` — 文档评论

| 字段 | 类型 | 约束 | 说明 |
| --- | --- | --- | --- |
| `id` | bigint | PK | 雪花 ID |
| `doc_id` | bigint | NOT NULL, FK → documents.id, ON DELETE CASCADE | 所属文档 |
| `parent_id` | bigint | NULL, FK → comments.id, ON DELETE CASCADE | 父评论；v1 只支持一级回复 |
| `anchor_start` / `anchor_end` | int | NULL | 历史文本锚点；新评论为整篇文档级，不再写入 |
| `body` | text | NOT NULL | 评论内容 |
| `author_id` | bigint | NOT NULL, FK → users.id | 作者 |
| `resolved` | boolean | NOT NULL, DEFAULT false | 是否已解决 |
| `created_at` / `updated_at` | timestamptz | NOT NULL | 时间戳 |

索引：`idx_comments_doc_parent (doc_id, parent_id)`。

#### 9. `media` — 媒体附件

| 字段 | 类型 | 约束 | 说明 |
| --- | --- | --- | --- |
| `key` | varchar(128) | PK | 随机存储键，同时作为访问路径 |
| `owner_id` | bigint | NOT NULL, FK → users.id | 上传者 |
| `doc_id` | bigint | NULL, FK → documents.id, ON DELETE SET NULL | 关联文档；头像为 NULL |
| `purpose` | varchar(16) | NOT NULL | `avatar` / `doc-image` / `doc-file` |
| `file_name` | varchar(255) | NOT NULL | 原始文件名 |
| `size` | bigint | NOT NULL | 字节数，≤ 20MB |
| `mime` | varchar(128) | NOT NULL | 服务端识别的 MIME |
| `created_at` | timestamptz | NOT NULL | 上传时间 |

索引：`idx_media_owner_id`、`idx_media_doc_id`。文件本体保存在 `APP_MEDIA_DIR`，数据库只存元数据。

#### 10. `share_links` — 公开分享链接（P2）

| 字段 | 类型 | 约束 | 说明 |
| --- | --- | --- | --- |
| `id` | bigint | PK | 雪花 ID |
| `token` | varchar(64) | NOT NULL, UNIQUE | 不可猜测的公开 token |
| `doc_id` | bigint | NULL, FK → documents.id, ON DELETE CASCADE | 文档分享 |
| `space_id` | bigint | NULL, FK → spaces.id, ON DELETE CASCADE | 空间分享 |
| `created_by` | bigint | NOT NULL, FK → users.id | 创建者 |
| `created_at` | timestamptz | NOT NULL | 创建时间 |

索引：`idx_share_links_doc_id`、`idx_share_links_space_id`。`doc_id` 与 `space_id` 二选一，公开接口只读。

#### 11. `audit_logs` — 操作审计（P2）

| 字段 | 类型 | 约束 | 说明 |
| --- | --- | --- | --- |
| `id` | bigint | PK | 雪花 ID |
| `space_id` | bigint | NOT NULL, FK → spaces.id, ON DELETE CASCADE | 所属空间 |
| `actor_id` | bigint | NOT NULL, FK → users.id | 操作者 |
| `action` | varchar(64) | NOT NULL | 动作，如 `version.rollback` |
| `target_type` / `target_id` | varchar(32) / bigint | NOT NULL / NULL | 目标资源 |
| `details` | text | NULL | JSON 上下文 |
| `created_at` | timestamptz | NOT NULL | 时间 |

索引：`idx_audit_logs_space_created (space_id, created_at)`。仅 OWNER / ADMIN 可查询。

#### 12. `site_settings` — 站点身份（P2）

| 字段 | 类型 | 约束 | 说明 |
| --- | --- | --- | --- |
| `id` | integer | PK | 固定为 1 的单例行 |
| `site_name` / `site_short_name` | varchar(128) / varchar(64) | NOT NULL | 站点全称 / 简称 |
| `site_subtitle` / `site_description` | varchar(128) / varchar(512) | NOT NULL | 副标题 / 描述 |
| `logo_url` | varchar(512) | NOT NULL | Logo / favicon 地址 |
| `creator_name` / `creator_url` | varchar(255) / varchar(512) | NOT NULL | 创建者 / 组织身份 |
| `footer_text` | varchar(255) | NOT NULL | 页脚文案 |
| `contact_email` | varchar(255) | NOT NULL, DEFAULT `''` | 联系邮箱 |
| `allow_registration` | boolean | NOT NULL, DEFAULT true | 是否允许公开注册 |
| `updated_at` | timestamptz | NOT NULL | 更新时间 |

仅站点管理员可写；公开 `GET /site` 与 SSR 页面读取。首个用户自动成为站点管理员，并保证至少保留一个可用管理员。

#### 13. `user_groups` / `user_group_members` / `space_group_grants` — 全局用户组（P2）

- `user_groups`：全局用户组，站点管理员维护；`name` 唯一。
- `user_group_members`：`group_id` + `user_id` 复合主键。
- `space_group_grants`：`space_id` + `group_id` 复合主键，`permission` 为 READ/WRITE/MANAGE；空间管理员授权。
- 有效角色 = max(直接成员角色, 用户所属全局组在该空间获得的最高权限)。组成员无需是空间直接成员。
- 这是 POSIX 的 user / group / other 模型中 group 部分的落地；页面继承空间组权限。


## 多数据库策略

### 为什么同时支持三种

| 数据库 | 定位 | 理由 |
| --- | --- | --- |
| PostgreSQL | 生产首选 | 功能完整、部分索引 / JSONB / 全文检索能力强，Docker 一键启动 |
| MySQL | 兼容选项 | 校园/云环境常见，学生免费额度多；验证 SEAORM 方言可移植性 |
| SQLite | 本地开发 / 测试 | 零依赖、单文件、内存库跑测试快；降低新人上手门槛 |

同一份代码通过 `DATABASE_URL` 的 scheme 自动选择方言（`db::connect`），迁移与实体只写一份。

### 方言兼容规则

| 问题 | 规则 / 现状 |
| --- | --- |
| 自增主键 | **不使用**。应用层生成雪花 ID，`auto_increment = false` |
| 时间类型 | 统一 `timestamp_with_time_zone`；MySQL 侧由 SeaORM 映射，注意不能依赖 `now()` 之外的方言函数 |
| 布尔类型 | 使用逻辑布尔，不手写 `TINYINT(1)` 判断 |
| 部分唯一索引 | PostgreSQL / SQLite 用部分索引；MySQL 用 STORED 生成列 + 唯一索引。迁移按 `manager.get_database_backend()` 分支生成 SQL（见下） |
| `CHECK` 约束 | MySQL 8.0.16+ 与 SQLite 均支持；旧版本 MySQL 会忽略，因此业务层仍需校验角色取值 |
| 大小写敏感 | 邮箱在写入与查询前统一小写，避免数据库排序规则差异 |
| 事务与隔离级别 | 只用默认隔离级别 + 条件更新，不依赖数据库特有的 `LOCK IN SHARE MODE` 语法 |

### 方言差异的落地方式：以「活跃文档标题唯一」为例

需求是「同一空间内**活跃**文档标题唯一，回收站中的文档不占位」。不同数据库的支持能力不同，`crates/migration/src/m20261008_000006_create_documents.rs` 用 `match manager.get_database_backend()` 分支处理：

**PostgreSQL / SQLite：部分唯一索引**

```sql
CREATE UNIQUE INDEX uniq_documents_space_title_active
ON documents (space_id, title) WHERE deleted_at IS NULL
```

索引只覆盖 `deleted_at IS NULL` 的行，天然忽略回收站文档。

**MySQL：STORED 生成列 + 唯一索引**

MySQL 不支持部分索引，改为新增生成列：活跃文档取 `title`，回收站文档取 `NULL`，再对 `(space_id, active_title)` 建唯一索引：

```sql
ALTER TABLE documents
  ADD COLUMN active_title VARCHAR(255)
  GENERATED ALWAYS AS (CASE WHEN deleted_at IS NULL THEN title ELSE NULL END) STORED;
CREATE UNIQUE INDEX uniq_documents_space_title_active
  ON documents (space_id, active_title);
```

MySQL 的唯一索引允许多个 `NULL`，因此回收站中的重名文档不会互相冲突，语义与部分索引一致。

**其他后端**：直接返回 `DbErr::Migration`，明确报错而不是静默降级。

这个方案带来的注意点：

- `active_title` 是数据库侧的派生列，SeaORM 实体里**不定义**它（实体查询按列名显式选择，不受影响）；写数据时也不能直接赋值。
- 未来若要彻底移除该列，需要成对修改 `up` / `down` 或新增迁移。
- **排序规则差异**：`docker-compose.yml` 中 MySQL 使用 `utf8mb4_unicode_ci`（大小写不敏感），PostgreSQL 默认大小写敏感。因此 `Title` 与 `title` 在 MySQL 上会判定为重复、在 PostgreSQL 上不会。业务层如需要统一语义，应在写入前做大小写归一化（P2 规划）。
- 迁移代码中的原生 SQL 是**唯一允许的字符串 SQL**（DDL 无参数化 API），其余查询必须使用 SeaORM / sqlx 参数化。

### 测试矩阵（规划中）

| 场景 | PostgreSQL | MySQL | SQLite |
| --- | --- | --- | --- |
| 迁移 `up` / `down` | CI 容器 | CI 容器（profile） | 本地 + CI 内存库 |
| repository 集成测试 | CI 容器 | CI 容器 | 默认 |
| 单元测试 | — | — | `sqlite::memory:`（最快） |

## 横切关注点

### 错误模型

接口契约（[`api.md`](api.md) §1.3）规定失败响应固定为：

```json
{
  "error": {
    "code": "CONFLICT",
    "message": "文档已被他人修改，请刷新后重试",
    "details": {}
  }
}
```

`code` 为稳定的大写枚举，客户端据此分支；`message` 仅用于展示；`details` 承载字段级错误、冲突版本号等上下文。

| HTTP | `code` | 使用场景 |
| --- | --- | --- |
| 400 | `VALIDATION_FAILED` | 参数校验失败，`details` 给出字段级错误 |
| 401 | `UNAUTHORIZED` | 未登录或 Token 失效 |
| 401 | `TWO_FACTOR_REQUIRED` | 需要第二步验证，`details.challenge_id` |
| 403 | `FORBIDDEN` | 已登录但无权限 |
| 403 | `ACCOUNT_DISABLED` | 账号被禁用 |
| 404 | `NOT_FOUND` | 资源不存在或不可见；路由不匹配时也返回该结构 |
| 409 | `CONFLICT` | 版本冲突 / 重名 / 状态不允许 |
| 429 | `RATE_LIMITED` | 触发限流 |
| 500 | `INTERNAL` | 服务器内部错误，`message` 固定为「服务器内部错误」，细节只写日志 |

约定：`AppError` 已按契约输出大写 `code` 与可选 `details`；新增错误码必须同步更新 [`api.md`](api.md) 与后端测试，客户端不要依赖 `message` 文案。

### 请求 ID、日志与 tracing

- 中间件顺序（由外到内）：CORS → Timeout → RequestId（`SetRequestIdLayer`）→ Trace → 业务路由。
- `x-request-id`：客户端可传入，缺失时自动生成 UUID；响应头回传，日志的 span 中携带，便于全链路排查。
- `TraceLayer::new_for_http()` 为每个请求生成 span 并记录方法、路径、状态码、耗时。
- 日志初始化在 `telemetry::init(&config.log_filter)`，支持 `RUST_LOG` 过滤表达式。
- `db::connect()` 会打印后端类型（`Postgres` / `MySql` / `Sqlite`）与是否内存库。

### 配置

所有配置来自环境变量（`config.rs`），启动时一次性校验，非法值直接失败并提示具体变量名。`AppState` 持有 `AppConfig` 的克隆，handler 通过 `State<AppState>` 访问。完整变量表见 [`development.md`](development.md#环境变量)。

### 健康检查

| 接口 | 行为 | 成功 | 失败 |
| --- | --- | --- | --- |
| `GET /healthz` | 不访问数据库，固定返回 | `200 {"status":"ok","service":"knowledgebase-server","version":"0.1.0"}` | — |
| `GET /readyz` | `db.ping()` | `200 {"status":"ready","database":"up"}` | `503 {"status":"degraded","database":"down"}` |

部署约定：存活探针用 `/healthz`，就绪探针用 `/readyz`；`/readyz` 失败时网关不应把流量转发到该实例。

### CORS

- `APP_CORS_ORIGINS` 为空 → 允许任意来源（仅建议本地开发）。
- 配置后按逗号分隔白名单放行，允许方法 `GET/POST/PUT/PATCH/DELETE/OPTIONS`，允许头 `Accept/Authorization/Content-Type/Origin/x-request-id`，暴露 `x-request-id`。
- 生产环境必须显式配置，禁止留空。

### 超时

`APP_REQUEST_TIMEOUT_SECS`（默认 30 秒）由 `TimeoutLayer::with_status_code` 强制，超时统一返回 `408 Request Timeout`。长耗时任务（导出、批量迁移）应拆到后台任务，不要占用请求超时预算。

### 鉴权

- 双 Token（[`api.md`](api.md) §1.2）：访问令牌 JWT（HS256 或 EdDSA，密钥来自环境变量），有效期 **2 小时**，载荷含 `sub`（用户 ID）、`tv`（token_version）、`exp`；刷新令牌随机 256 位，SHA-256 后入库，有效期 **30 天**，每次刷新轮换。
- 鉴权中间件在 `routes` 之前提取 `Authorization: Bearer <token>`，校验签名、过期时间、`users.is_disabled`、`users.token_version`。
- 2FA：登录密码通过但 `totp_enabled = true` 时返回 `401 TWO_FACTOR_REQUIRED`，`details.challenge_id` 指向一次性挑战；客户端再调 `POST /api/v1/auth/login/2fa {challenge_id, code}` 换取 Token。
- 媒体读取额外接受 `kb_access_token` Cookie，供 `<img>` / `<a>` 等无法附加 Authorization 头的浏览器请求使用；业务写接口仍只接受 Bearer，避免 CSRF。
- 修改密码：校验旧密码后更新 `password_hash` 并 `token_version + 1`，其他端访问令牌立即失效；同时吊销该用户全部 refresh token。
- 刷新令牌载体（请求体 vs httpOnly Cookie）仍是 [`api.md`](api.md) §12 的待定项，接口表暂按请求体 `{ refresh_token }` 设计。

### 限流

- 登录 / 注册按邮箱维度、2FA 按挑战维度限流：默认 5 次 / 分钟（2FA 10 次 / 分钟），超过返回 `429 RATE_LIMITED`。
- 实现为单实例内存固定窗口（`rate_limit.rs`），服务重启后计数清空；多实例部署时迁移到 Redis（P2）。
- 写操作的用户维度限流待补。

## 非功能设计

### 性能

| 关注点 | 设计 |
| --- | --- |
| 响应指标 | 编辑器首屏 ≤ 3s（常规文档）；文档保存响应 ≤ 500ms；列表页首屏 ≤ 1.5s（PRD §4） |
| 列表查询 | 空间文档列表走 `(space_id, deleted_at)` 索引；版本列表走 `(doc_id, version)` 唯一索引 |
| 大字段 | `content` 只在详情/保存接口读取；列表与版本列表不返回全文 |
| 分页 | 统一 `page` / `page_size`（默认 20，最大 100），返回 `total`；深分页可改用游标（P2） |
| 连接池 | 默认最大 10 连接、连接/获取超时 10 秒；内存 SQLite 固定 1 连接 |
| 乐观锁 | 单条条件 UPDATE，无悲观锁、无长事务 |
| 版本膨胀 | 后续引入版本保留策略（最近 N 个 + 每日快照）与归档清理 |
| 未来 | 读多写少后加缓存（空间信息、成员权限），注意「改密码/移出成员」时的缓存失效 |

### 安全

| 风险 | 措施 |
| --- | --- |
| 传输安全 | 生产全站 HTTPS（PRD §4） |
| 密码泄露 | argon2 加盐散列，永不记录明文；`password_hash` 不进入任何 API 响应 |
| 令牌泄露 | refresh token 只存 SHA-256；访问令牌 2 小时；`token_version` 支持全端下线 |
| TOTP 密钥泄露 | 应用层加密后存储（加密密钥独立于数据库，见规划） |
| 越权 | 所有空间/文档操作在 service 层查 `space_members`；非成员返回 404、角色不足返回 403；不信任前端传入的角色 |
| 参数注入 | 全量参数校验与输出转义；全部使用 SeaORM / sqlx 参数化查询，禁止字符串拼接 SQL（迁移中的 DDL 除外） |
| 上传滥用 | 图片 / 视频 / 文件按 MIME 与扩展名白名单校验，单文件 ≤ 20MB（P1 媒体附件） |
| 信息泄露 | `INTERNAL` 不返回内部细节；日志中 `DATABASE_URL` 密码被 `redact_database_url` 打码 |
| CORS | 生产显式白名单 |
| 限流 / 爆破 | 登录、注册、TOTP 接口内存限流（单实例；多实例迁移 Redis） |
| 软删除数据残留 | 回收站 30 天后物理删除；用户注销时按需匿名化（P2） |

### 可靠性

- 保存链路：正文更新与版本快照在同一事务内提交，事务失败不返回成功。
- 自动保存兜底：前端在保存失败时写入本地缓存 / 离线暂存，恢复网络后续传（PRD §4）。
- 回收站：软删除后保留 30 天，到期由后台任务物理清理（P1）。
- 迁移：发布时先迁移后启动新版本，迁移保持向后兼容（先加列不删列，下一版本再清理）。

### 兼容性

- 浏览器：Chrome / Edge / Firefox / Safari 最近两个大版本（PRD §4）。
- 不提供独立移动端 App，响应式 Web 优先。

### 可观测性

- **日志**：结构化 `tracing`，包含请求 ID、方法、路径、状态码、耗时；错误日志包含错误链。
- **指标**（规划中）：请求量、错误率、P95 延迟、连接池使用率、迁移状态；使用 `metrics` + Prometheus 导出。
- **追踪**（规划中）：当前是单服务 span；未来接入 OpenTelemetry，把 HTTP → service → SQL 串成完整 trace。
- **审计**（规划中）：文档保存、成员变更、登录事件写入审计表，满足社团事后追溯需求。

### 部署拓扑（规划中）

```mermaid
flowchart LR
    User["浏览器"] --> CDN["静态资源 CDN / Nginx"]
    CDN --> Nuxt["Nuxt SSR 容器<br/>apps/web"]
    CDN --> API["knowledgebase-server<br/>Rust 容器"]
    API --> DB[("PostgreSQL<br/>主库 + 备份")]
    API --> OSS[("对象存储<br/>附件/图片，P1")]
    API --> Redis[("Redis<br/>限流/缓存，P2")]
    Monitor["Prometheus + Grafana"] -.采集.-> API
    Logs["日志收集"] -.采集.-> API
```

部署形态建议：

- 单机模式：`docker compose` 同时跑 `web` + `server` + `postgres`，适合社团初期。
- 小规模集群：server 无状态，可水平扩展；迁移在发布阶段由单独 Job 执行（`APP_RUN_MIGRATIONS=false`）。
- 发布顺序：先迁移后启动新版本；迁移保持向后兼容（先加列不删列，下一版本再清理）。
- 主机选址（PRD §4）：生产以香港服务器（免备案）为主；IPv6-only 备用机（无 80/443）仅作测试环境，不承载正式流量。

## 演进路线图

产品优先级以 [`prd.md`](prd.md) §3 为准；以下勾选项描述工程落地状态。

### P0：核心闭环（已完成）

- [x] Rust virtual workspace、pnpm workspace monorepo 骨架
- [x] 配置加载、多数据库连接池、迁移执行、统一错误模型、日志、请求 ID、超时、CORS、健康检查
- [x] 15 张表迁移 + SeaORM 实体
- [x] 三种数据库方言兼容（MySQL 部分唯一索引用生成列替代）
- [x] 认证：注册、登录、TOTP 登录挑战、刷新令牌轮换、登出、改密码、个人资料
- [x] 空间：CRUD、成员管理、角色判定、平铺文档列表
- [x] 文档：CRUD、软删除、内容 `GET` / `PUT` / `PATCH`（`base_rev` 乐观锁）
- [x] 历史版本：保存快照、列表、详情、diff、回滚
- [x] 权限：服务端按空间角色鉴权，不可见资源返回 404
- [x] 前端：Milkdown 编辑器、自动保存 / 手动保存、版本列表 / 对比 / 回滚
- [x] 接口契约 v0.1、前后端联调与集成测试

### P1：体验完整（PRD §3.2）

- [x] 评论系统（整篇文档级评论、线程、回复、标记已解决；@提及 UI 待补）
- [x] 媒体附件（图片 / 视频 / 文件，单文件 ≤ 20MB，编辑器上传入口）
- [x] 全文搜索（标题 + 正文，高亮片段）
- [x] 回收站界面（空间级列表与还原）
- [x] 自动保存离线兜底与恢复续传（localStorage 草稿恢复）
- [x] 限流（登录 / 注册 / 2FA 内存限流）
- [x] 回收站 30 天清理任务
- [ ] 版本保留策略

### P2：协作与规模化（PRD §3.3）

- [x] 实时协作（Yjs WebSocket + awareness + 30 秒回写；Milkdown 富文本视图融合待后续）
- [x] 公开分享（文档 / 空间只读链接）
- [x] 操作审计（删除、回滚、成员变更）
- [x] 树形目录（`parent_id` 启用，拖拽排序）
- [x] 站点身份自定义、两级账号权限、注册开关、Excel 批量导入
- [ ] 工程增强：可观测性（Prometheus / OpenTelemetry）、多实例部署、导入导出

## 术语表

| 术语 | 含义 |
| --- | --- |
| 空间（Space） | 知识的顶层容器，类似语雀的「知识库」，成员与权限以空间为单位 |
| 文档（Document） | 空间内的一篇 Markdown 内容，有标题、正文、版本号 |
| 版本（Version） | 一次保存生成的不可变快照，`document_versions.version` 与 `documents.revision` 对应 |
| revision | 文档内容版本号，每次保存 +1，用于乐观锁 |
| base_rev | 客户端提交保存时携带的「我基于哪个版本修改」，用于冲突检测 |
| 乐观锁 | 通过「条件更新 + 版本号」避免并发覆盖，不锁行 |
| 软删除 | 只写 `deleted_at` 不物理删除，进入回收站 |
| 雪花 ID | 应用层生成的 64 位有序唯一 ID，不依赖数据库自增 |
| TOTP | 基于时间的一次性密码（两步验证） |
| Refresh Token Rotation | 每次刷新都吊销旧令牌并签发新令牌 |
| OWNER / ADMIN / EDITOR / VIEWER | 空间四级角色，权限由高到低 |

## 相关文档

- 产品需求：[`prd.md`](prd.md)
- 接口契约：[`api.md`](api.md)
- 开发指南：[`development.md`](development.md)
- 架构决策：[`adr/0001-monorepo-and-tech-stack.md`](adr/0001-monorepo-and-tech-stack.md)
- 前端架构：[`apps/web/docs/architecture/clean-architecture.md`](../apps/web/docs/architecture/clean-architecture.md)
- 贡献流程：[`CONTRIBUTING.md`](../CONTRIBUTING.md)
