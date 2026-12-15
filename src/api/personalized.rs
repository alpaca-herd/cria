use super::Query;
use crate::error::Result;
/// 个性化推荐歌单
/// 对应 Node.js module/personalized.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 推荐歌单
    /// 对应 /personalized
    pub async fn personalized(&self, query: &Query) -> Result<ApiResponse> {
        let data = json!({
            "limit": query.get_i64("limit", 30),
            "total": true,
            "n": 1000
        });
        self.request(
            "/api/personalized/playlist",
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}
