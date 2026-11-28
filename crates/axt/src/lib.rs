//! Axum + Toasty 参考模板：`api/`（客户端入口）、`app/`（装配）、`jobs/`（定时作业）、`domain/`（按能力切片）、`infra/`（连接、日志、存储、实时）。
//!
//! 分层、约定与「为什么这么做」见 `AGENTS.md`；长文取舍见 `docs/architecture.md`。
#![cfg_attr(not(test), warn(clippy::unwrap_used))]

pub mod api;
pub mod app;
pub mod cli;
pub mod config;
pub mod domain;
pub mod error;
pub mod infra;
pub mod jobs;

pub use error::{AppError, Result};
