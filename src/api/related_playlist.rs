use crate::error::Result;
use crate::request::{ApiClient, ApiResponse};
use encoding_rs::{Encoding, UTF_8};
use http::header::CONTENT_TYPE;
use mime::Mime;
use regex_lite::Regex;
use serde_json::json;

impl ApiClient {
    /// 相关歌单
    /// 对应 Node.js module/related_playlist.js，按网页响应的 BOM 或声明的字符集解码。
    pub async fn related_playlist(&self, query: &super::Query) -> Result<ApiResponse> {
        let id = query.get_or("id", "0");
        let url = format!("https://music.163.com/playlist?id={}", id);

        let resp = self.direct(self.client.get(&url)?).await?;
        let status = i64::from(resp.status().as_u16());
        // 保持 cyper::Response::text 的 charset 与 BOM 语义，同时沿用直连请求期限。
        let encoding = resp
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|header| header.to_str().ok()?.parse::<Mime>().ok())
            .and_then(|mime| Encoding::for_label(mime.get_param("charset")?.as_str().as_bytes()))
            .unwrap_or(UTF_8);
        let (html, _, _) = encoding.decode(resp.body());

        let pattern = Regex::new(
            r#"<div class="cver u-cover u-cover-3">[\s\S]*?<img src="([^"]+)">[\s\S]*?<a class="sname f-fs1 s-fc0" href="([^"]+)"[^>]*>([^<]+?)</a>[\s\S]*?<a class="nm nm f-thide s-fc3" href="([^"]+)"[^>]*>([^<]+?)</a>"#,
        ).map_err(|e| crate::error::NcmError::Unknown(e.to_string()))?;

        let mut playlists = Vec::new();
        for caps in pattern.captures_iter(&html) {
            let cover_img_url = caps.get(1).map(|m| m.as_str()).unwrap_or("");
            let playlist_href = caps.get(2).map(|m| m.as_str()).unwrap_or("");
            let name = caps.get(3).map(|m| m.as_str()).unwrap_or("");
            let user_href = caps.get(4).map(|m| m.as_str()).unwrap_or("");
            let nickname = caps.get(5).map(|m| m.as_str()).unwrap_or("");

            let user_id = user_href
                .strip_prefix("/user/home?id=")
                .unwrap_or(user_href);
            let playlist_id = playlist_href
                .strip_prefix("/playlist?id=")
                .unwrap_or(playlist_href);
            let cover = cover_img_url
                .strip_suffix("?param=50y50")
                .unwrap_or(cover_img_url);

            playlists.push(json!({
                "creator": {
                    "userId": user_id,
                    "nickname": nickname
                },
                "coverImgUrl": cover,
                "name": name,
                "id": playlist_id
            }));
        }

        Ok(ApiResponse {
            status,
            body: json!({ "code": 200, "playlists": playlists }),
            cookie: vec![],
        })
    }
}

#[cfg(test)]
mod tests;
