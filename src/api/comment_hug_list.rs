use super::Query;
use crate::error::Result;
/// 评论抱一抱列表
/// 对应 Node.js module/comment_hug_list.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 评论抱一抱列表
    /// 对应 /comment/hug/list
    pub async fn comment_hug_list(&self, query: &Query) -> Result<ApiResponse> {
        let thread_id = query
            .resource_thread(query.get("sid").unwrap_or("0"))
            .unwrap_or_default();
        let data = json!({
            "targetUserId": query.get_or("uid", "0"),
            "commentId": query.get_or("cid", "0"),
            "cursor": query.get_or("cursor", "-1"),
            "threadId": thread_id,
            "pageNo": query.get_i64("page", 1),
            "idCursor": query.get_i64("idCursor", -1),
            "pageSize": query.get_i64("pageSize", 100)
        });
        self.request(
            "/api/v2/resource/comments/hug/list",
            data,
            query.to_option(CryptoType::default()),
        )
        .await
    }
}
