use super::Query;
use crate::error::Result;
/// 评论点赞
/// 对应 Node.js module/comment_like.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::{Value, json};

fn payload(query: &Query) -> Result<Value> {
    Ok(json!({
        "threadId": query.action_thread()?,
        "commentId": query.get("cid").unwrap_or("0")
    }))
}

impl ApiClient {
    /// 评论点赞/取消点赞
    /// 对应 /comment/like。`type=6` 必须传完整 `threadId`，不使用 `id`。
    pub async fn comment_like(&self, query: &Query) -> Result<ApiResponse> {
        let path = if query.toggle()? { "like" } else { "unlike" };
        let data = payload(query)?;
        self.request(
            &format!("/api/v1/comment/{}", path),
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}

#[cfg(test)]
mod tests;
