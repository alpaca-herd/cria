use super::Query;
use crate::error::Result;
/// 用户歌单
/// 对应 Node.js module/user_playlist.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 用户歌单
    /// 对应 /user/playlist
    pub async fn user_playlist(&self, query: &Query) -> Result<ApiResponse> {
        let data = json!({
            "uid": query.get_or("uid", "0"),
            "limit": query.get_i64("limit", 30),
            "offset": query.get_i64("offset", 0),
            "includeVideo": true
        });
        self.request(
            "/api/user/playlist",
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}
