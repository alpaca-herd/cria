use super::Query;
use crate::error::{NcmError, Result};
/// 发送/删除/回复评论
/// 对应 Node.js module/comment.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 发送/删除/回复评论
    /// 对应 /comment
    /// t: 1=发送, 0=删除, 2=回复
    pub async fn comment(&self, query: &Query) -> Result<ApiResponse> {
        let action = match query.get("t") {
            Some("1") => "add",
            Some("0") => "delete",
            Some("2") => "reply",
            _ => return Err(NcmError::InvalidParam("t 必须为 1、0 或 2".into())),
        };
        let mut data = json!({ "threadId": query.action_thread()? });
        if action != "add" {
            data["commentId"] = json!(query.get("commentId").unwrap_or("0"));
        }
        if action != "delete" {
            data["content"] = json!(query.get("content").unwrap_or_default());
        }
        let mut option = query.to_option(CryptoType::Eapi);
        option.check_token = true;
        self.request(&format!("/api/resource/comments/{}", action), data, option)
            .await
    }
}
