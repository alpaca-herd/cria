//! CRIA (Cloud-music Rust Integration API)：网易云音乐 API 的 Rust 原生客户端。
//!
//! 由 CNMPlayer 独立维护，源自 ncm-api-rs 对 NeteaseCloudMusicApi Enhanced 的 Rust 移植。
//! 当前接口语义主要参考 [MFC-Creations/NeteaseCloudMusicApi](https://github.com/MFC-Creations/NeteaseCloudMusicApi)，
//! 不依赖 Node.js。运行在 compio 上，通过注入的 cyper 客户端发起请求。接口说明见仓库 `docs/API.md`。
//! 使用 [`ApiResponse::business_code`] 读取业务码，连续翻页参见 [`PlaylistSnapshot`]。

#![deny(unsafe_code)]

pub mod api;
pub mod crypto;
pub mod error;
pub mod request;
mod upload;
pub mod util;

#[cfg(test)]
mod test_http;

pub use api::{PlaylistSnapshot, Query};
pub use error::NcmError;
pub use request::{ApiClient, ApiResponse, CryptoType, RequestOption};
