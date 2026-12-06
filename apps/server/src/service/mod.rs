//! 业务层：用例编排、权限判定与事务边界。
//!
//! HTTP 层只负责解析参数与组装响应，具体规则放在这里。

pub mod admin_users;
pub mod audit;
pub mod auth;
pub mod comments;
pub mod documents;
pub mod groups;
pub mod maintenance;
pub mod media;
pub mod permissions;
pub mod search;
pub mod share;
pub mod site;
pub mod spaces;
pub mod users;
pub mod versions;
