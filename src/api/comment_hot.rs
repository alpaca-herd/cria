use super::Query;
use crate::error::Result;
/// 热门评论
/// 对应 Node.js module/comment_hot.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 热门评论
    /// 对应 /comment/hot
    pub async fn comment_hot(&self, query: &Query) -> Result<ApiResponse> {
        let id = query.get("id").unwrap_or("0");
        let thread_id = query.resource_thread(id).unwrap_or_default();
        let data = json!({
            "rid": id,
            "limit": query.get_i64("limit", 20),
            "offset": query.get_i64("offset", 0),
            "beforeTime": query.get_i64("before", 0)
        });
        self.request(
            &format!("/api/v1/resource/hotcomments/{}", thread_id),
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}
