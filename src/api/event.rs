use super::Query;
use crate::error::Result;
/// 动态
/// 对应 Node.js module/event.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 获取动态
    /// 对应 /event
    pub async fn event(&self, query: &Query) -> Result<ApiResponse> {
        let data = json!({
            "pagesize": query.get_i64("pagesize", 20),
            "lasttime": query.get_i64("lasttime", -1)
        });
        self.request(
            "/api/v1/event/get",
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}
