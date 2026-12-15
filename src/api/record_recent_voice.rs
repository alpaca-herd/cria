use super::Query;
use crate::error::Result;
/// 最近播放-声音
/// 对应 Node.js module/record_recent_voice.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 最近播放-声音
    /// 对应 /record/recent/voice
    pub async fn record_recent_voice(&self, query: &Query) -> Result<ApiResponse> {
        let data = json!({
            "limit": query.get_i64("limit", 100)
        });
        self.request(
            "/api/play-record/voice/list",
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}
