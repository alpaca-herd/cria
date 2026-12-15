use super::Query;
use crate::error::Result;
/// 排行榜歌手
/// 对应 Node.js module/toplist_artist.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 排行榜歌手
    /// 对应 /toplist/artist
    pub async fn toplist_artist(&self, query: &Query) -> Result<ApiResponse> {
        let data = json!({
            "type": query.get_i64("type", 1),
            "limit": query.get_i64("limit", 100),
            "offset": query.get_i64("offset", 0),
            "total": true
        });
        self.request(
            "/api/toplist/artist",
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}
