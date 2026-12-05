# 天津科技大学开放原子开源协会 - 知识库

类语雀知识库项目，基于 Nuxt 4 + Vue 3 构建。

## 已实现功能

- 邮箱注册 / 登录 / 登出、TOTP 两步验证、修改密码；
- 知识空间与成员角色（OWNER / ADMIN / EDITOR / VIEWER）；
- Milkdown Markdown 编辑器、自动保存、历史版本、diff 与回滚；
- 文档评论、全文搜索、回收站与还原；
- 账号设置（昵称、头像、密码、TOTP）；
- 站点身份自定义、站点管理员 / 普通用户两级权限、注册开关、手工建号与 Excel 批量导入；
- 实时协作（Yjs WebSocket + 在线状态）、公开分享、操作审计、树形目录与拖拽排序。

## 技术栈

- **框架**: [Nuxt 4](https://nuxt.com)
- **UI**: Vue 3 + TypeScript
- **编辑器**: [Milkdown](https://milkdown.dev)
- **架构**: Clean Architecture
- **包管理**: pnpm

## 快速开始

前端默认请求 `http://localhost:8080/api/v1`。后端地址不同时，复制 `apps/web/.env.example` 为 `apps/web/.env` 并修改：

```bash
NUXT_PUBLIC_API_BASE=http://127.0.0.1:8080/api/v1
```


```bash
# 安装依赖
pnpm install

# 启动开发服务器
pnpm dev

# 构建生产版本
pnpm build

# 预览生产版本
pnpm preview
```

## 开发命令

| 命令                  | 说明                  |
| --------------------- | --------------------- |
| `pnpm dev`            | 启动开发服务器        |
| `pnpm build`          | 构建生产版本          |
| `pnpm generate`       | 静态站点生成          |
| `pnpm lint`           | ESLint 检查并自动修复 |
| `pnpm run lint:check` | ESLint 只检查不修改   |
| `pnpm format`         | Prettier 代码格式化   |
| `pnpm typecheck`      | TypeScript 类型检查   |
| `pnpm test`           | 运行单元测试          |

## 提交规范

项目使用 [Conventional Commits](https://www.conventionalcommits.org/) 规范，通过 `commitlint`、自定义校验器和 `husky` 强制执行。

```
type(scope): 中文摘要

feat(auth): 添加用户登录功能
fix(api): 修复数据请求超时问题
docs(readme): 更新项目文档
```

普通提交只写一行 header；破坏性变更使用 `!` 并提供 `BREAKING CHANGE:` body。详见 [开发流程](docs/guides/development-workflow.md)。

### type 类型

| type       | 说明                   |
| ---------- | ---------------------- |
| `feat`     | 新功能                 |
| `fix`      | 修复 bug               |
| `docs`     | 文档更新               |
| `style`    | 代码格式（不影响逻辑） |
| `refactor` | 重构                   |
| `perf`     | 性能优化               |
| `test`     | 测试                   |
| `chore`    | 构建/工具变动          |
| `ci`       | CI 配置                |
| `revert`   | 回滚                   |

## 项目结构

```
├── app/                    # Nuxt 表现层
├── domain/                 # 领域规则
├── application/            # 用例和端口
├── interface-adapters/     # 输入输出适配
├── infrastructure/         # 外部驱动和组合根
├── server/                 # Nuxt 服务端入口
├── shared/                 # 跨端基础代码
├── docs/                   # 架构、指南、ADR 和阶段性计划
├── nuxt.config.ts          # Nuxt 配置
└── AGENTS.md               # 项目协作规约
```

架构入门请阅读 [Clean Architecture 说明](docs/architecture/clean-architecture.md)，目录职责请阅读 [目录速查](docs/architecture/directory-map.md)。

## 贡献

请阅读 [CONTRIBUTING.md](./CONTRIBUTING.md) 了解贡献流程。

## License

[AGPL-3.0](./LICENSE)
