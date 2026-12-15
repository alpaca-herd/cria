use super::Query;
use crate::error::{NcmError, Result};
/// 收藏/取消收藏歌曲到歌单
/// 对应 Node.js module/playlist_tracks.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 收藏/删除歌曲到歌单
    /// 对应 /playlist/tracks
    pub async fn playlist_tracks(&self, query: &Query) -> Result<ApiResponse> {
        let Some(op @ ("add" | "del")) = query.get("op") else {
            return Err(NcmError::InvalidParam("op 必须为 add 或 del".into()));
        };
        let tracks: Vec<&str> = query
            .get("tracks")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        let data = json!({
            "op": op,
            "pid": query.get("pid").unwrap_or("0"),
            "trackIds": serde_json::to_string(&tracks)?,
            "imme": "true"
        });
        self.request(
            "/api/playlist/manipulate/tracks",
            data,
            query.to_option(CryptoType::default()),
        )
        .await
    }
}
