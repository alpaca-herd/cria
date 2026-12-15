use super::Query;
use crate::error::Result;
/// 相似歌曲
/// 对应 Node.js module/simi_song.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 相似歌曲
    /// 对应 /simi/song
    pub async fn simi_song(&self, query: &Query) -> Result<ApiResponse> {
        let data = json!({
            "songid": query.get_or("id", "0"),
            "limit": query.get_i64("limit", 50),
            "offset": query.get_i64("offset", 0)
        });
        self.request(
            "/api/v1/discovery/simiSong",
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}
