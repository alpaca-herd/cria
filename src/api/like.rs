use super::Query;
use crate::error::Result;
/// 喜欢音乐
/// 对应 Node.js module/like.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::{Value, json};

fn payload(query: &Query) -> Result<Value> {
    let like = query.strict_bool("like", true)?;
    Ok(json!({
        "alg": "itembased",
        "trackId": query.get("id").unwrap_or("0"),
        "like": like,
        "time": "3"
    }))
}

impl ApiClient {
    /// 喜欢/取消喜欢音乐
    /// 对应 /like。`like` 只接受 `true`/`1`、`false`/`0`，省略时为 `true`。
    pub async fn like(&self, query: &Query) -> Result<ApiResponse> {
        let data = payload(query)?;
        self.request("/api/radio/like", data, query.to_option(CryptoType::Weapi))
            .await
    }
}

#[cfg(test)]
mod tests;
