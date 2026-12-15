use super::Query;
use crate::error::Result;
/// 热门歌手
/// 对应 Node.js module/top_artists.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 热门歌手
    /// 对应 /top/artists
    pub async fn top_artists(&self, query: &Query) -> Result<ApiResponse> {
        let data = json!({
            "limit": query.get_i64("limit", 50),
            "offset": query.get_i64("offset", 0),
            "total": true
        });
        self.request("/api/artist/top", data, query.to_option(CryptoType::Weapi))
            .await
    }
}
