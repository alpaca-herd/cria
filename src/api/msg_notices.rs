use super::Query;
use crate::error::Result;
/// 通知
/// 对应 Node.js module/msg_notices.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 通知
    /// 对应 /msg/notices
    pub async fn msg_notices(&self, query: &Query) -> Result<ApiResponse> {
        let data = json!({
            "limit": query.get_i64("limit", 30),
            "time": query.get_i64("lasttime", -1)
        });
        self.request("/api/msg/notices", data, query.to_option(CryptoType::Weapi))
            .await
    }
}
