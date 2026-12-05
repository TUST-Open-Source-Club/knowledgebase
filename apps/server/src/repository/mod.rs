//! 数据访问层：复杂查询、分页与条件更新集中在这里。
//!
//! 当前业务模块规模较小，部分查询直接写在 service 中；后续拆出 repository
//! 时保持「service 表达意图、repository 处理方言」的边界。

pub mod users;
