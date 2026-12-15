use super::Query;
use crate::error::Result;
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 检查音乐是否可用
    /// 对应 Node.js module/check_music.js（/check/music）
    pub async fn check_music(&self, query: &Query) -> Result<ApiResponse> {
        let id = query.get_i64("id", 0);
        let data = json!({
            "ids": format!("[{id}]"),
            "br": query.get_i64("br", 999000)
        });
        let mut response = self
            .request(
                "/api/song/enhance/player/url",
                data,
                query.to_option(CryptoType::Weapi),
            )
            .await?;

        // 仅补充可用性结论，不像上游那样用固定的 200 覆盖原业务码和明细。
        let code = &response.body["data"][0]["code"];
        let playable = response.business_code() == Some(200)
            && code.as_i64().or_else(|| code.as_str()?.parse().ok()) == Some(200);
        if let Some(body) = response.body.as_object_mut() {
            body.insert("success".into(), playable.into());
            if body
                .get("message")
                .and_then(|message| message.as_str())
                .is_none_or(|message| message.trim().is_empty())
            {
                let message = if playable {
                    "ok"
                } else {
                    "亲爱的,暂无版权"
                };
                body.insert("message".into(), message.into());
            }
        }
        Ok(response)
    }
}

#[cfg(test)]
mod tests;
