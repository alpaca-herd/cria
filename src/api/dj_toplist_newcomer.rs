use super::Query;
use crate::error::Result;
/// 电台新人榜
/// 对应 Node.js module/dj_toplist_newcomer.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 电台新人榜
    /// 对应 /dj/toplist/newcomer
    pub async fn dj_toplist_newcomer(&self, query: &Query) -> Result<ApiResponse> {
        let data = json!({
            "limit": query.get_i64("limit", 100),
            "offset": query.get_i64("offset", 0)
        });
        self.request(
            "/api/dj/toplist/newcomer",
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}
