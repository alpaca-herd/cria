use super::Query;
use crate::error::Result;
/// 楼层评论
/// 对应 Node.js module/comment_floor.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 楼层评论
    /// 对应 /comment/floor
    pub async fn comment_floor(&self, query: &Query) -> Result<ApiResponse> {
        let thread_id = query
            .resource_thread(query.get("id").unwrap_or("0"))
            .unwrap_or_default();
        let data = json!({
            "parentCommentId": query.get_or("parentCommentId", "0"),
            "threadId": thread_id,
            "time": query.get_i64("time", -1),
            "limit": query.get_i64("limit", 20)
        });
        self.request(
            "/api/resource/comment/floor/get",
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}
