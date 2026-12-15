use super::Query;
use crate::error::Result;
/// 已购单曲
/// 对应 Node.js module/song_purchased.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 已购单曲
    /// 对应 /song/purchased
    pub async fn song_purchased(&self, query: &Query) -> Result<ApiResponse> {
        let data = json!({
            "limit": query.get_i64("limit", 20),
            "offset": query.get_i64("offset", 0),
        });
        self.request(
            "/api/single/mybought/song/list",
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}
