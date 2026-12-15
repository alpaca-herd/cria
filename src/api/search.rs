use super::Query;
use crate::error::Result;
/// 搜索
/// 对应 Node.js module/search.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 搜索
    /// 对应 /search
    pub async fn search(&self, query: &Query) -> Result<ApiResponse> {
        let search_type = query.get_i64("type", 1);

        if search_type == 2000 {
            let data = json!({
                "keyword": query.get_or("keywords", ""),
                "scene": "normal",
                "limit": query.get_i64("limit", 30),
                "offset": query.get_i64("offset", 0)
            });
            self.request(
                "/api/search/voice/get",
                data,
                query.to_option(CryptoType::default()),
            )
            .await
        } else {
            let data = json!({
                "s": query.get_or("keywords", ""),
                "type": search_type,
                "limit": query.get_i64("limit", 30),
                "offset": query.get_i64("offset", 0)
            });
            self.request(
                "/api/search/get",
                data,
                query.to_option(CryptoType::default()),
            )
            .await
        }
    }
}
