use super::Query;
use crate::error::{NcmError, Result};
/// 收藏/取消收藏歌单
/// 对应 Node.js module/playlist_subscribe.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

fn action(query: &Query) -> Result<&'static str> {
    match query.get("t") {
        Some("1") => Ok("subscribe"),
        // 同时支持上游 SubAction.unsub 和歌单接口文档中的取消值。
        Some("0" | "2") => Ok("unsubscribe"),
        _ => Err(NcmError::InvalidParam("t 必须为 1、0 或 2".into())),
    }
}

impl ApiClient {
    /// 收藏/取消收藏歌单；与上游一致两种操作都带实时反作弊 token
    /// 对应 /playlist/subscribe
    pub async fn playlist_subscribe(&self, query: &Query) -> Result<ApiResponse> {
        let path = action(query)?;
        let data = json!({
            "id": query.get_or("id", "0")
        });
        let mut option = query.to_option(CryptoType::Eapi);
        option.check_token = true;
        self.request(&format!("/api/playlist/{}", path), data, option)
            .await
    }
}

#[cfg(test)]
mod tests;
