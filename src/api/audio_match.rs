use super::Query;
use crate::error::Result;
/// 听歌识曲
/// 对应 Node.js module/audio_match.js
///
/// 注意: Node.js 版本直接通过 axios GET 请求外部接口，
/// Rust 版本同样直接发送 HTTP GET 请求（经注入的 client，沿用调用方的代理配置）。
use crate::request::{ApiClient, ApiResponse};
use serde_json::json;

impl ApiClient {
    /// 听歌识曲
    /// 对应 /audio/match
    pub async fn audio_match(&self, query: &Query) -> Result<ApiResponse> {
        let duration = query.get_or("duration", "0");
        let audio_fp = query.get_or("audioFP", "");
        let encoded_fp = urlencoding::encode(&audio_fp);
        let url = format!(
            "https://interface.music.163.com/api/music/audio/match?sessionId=0123456789abcdef&algorithmCode=shazam_v2&duration={}&rawdata={}&times=1&decrypt=1",
            duration, encoded_fp
        );

        let response = self.direct(self.client.get(&url)?).await?;
        let mut body: serde_json::Value = serde_json::from_slice(response.body())?;

        Ok(ApiResponse {
            status: 200,
            body: json!({
                "code": 200,
                "data": body.get_mut("data").map(serde_json::Value::take),
            }),
            cookie: vec![],
        })
    }
}
