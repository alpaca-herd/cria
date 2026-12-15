use super::Query;
use super::cloud::file_size;
use crate::error::{NcmError, Result};
use crate::request::{ApiClient, ApiResponse, CryptoType};
use crate::upload::{checked, required, response_id};
use serde_json::{Value, json};

impl ApiClient {
    /// 仅检查能否导入。`id` 是原歌曲 ID，默认 -2，并非检查结果中的 `songId`。
    pub async fn cloud_import_check(&self, query: &Query) -> Result<ApiResponse> {
        let songs = json!([{
            "md5": required(query, "md5")?,
            "songId": query.get_i64("id", -2),
            "bitrate": required(query, "bitrate")?,
            "fileSize": required(query, "fileSize")?
        }]);
        self.request(
            "/api/cloud/upload/check/v2",
            json!({ "uploadType": 0, "songs": songs.to_string() }),
            query.to_option(CryptoType::default()),
        )
        .await
    }

    /// 云盘导入歌曲，对应 Node.js module/cloud_import.js。
    /// 未传 `songId` 时先检查；已有检查结果时可显式传入 `songId` 直接执行导入步骤。
    pub async fn cloud_import(&self, query: &Query) -> Result<ApiResponse> {
        let operation = self.operation(query);
        let song = required(query, "song")?;
        let song_id = if query.get("songId").is_some() {
            Value::from(required(query, "songId")?)
        } else {
            file_size(query, "fileSize")?;
            let mut check = checked(
                operation.cloud_import_check(query).await,
                "云盘导入检查失败",
            )?;
            let item = &check.body["data"][0];
            // 0 可以导入，1 已在云盘，2 不能导入。不能将未知状态当作允许写入。
            if let Some(state) = item.get("upload")
                && state.as_i64() != Some(0)
                && state.as_str() != Some("0")
            {
                return Err(NcmError::Unknown("云盘检查未允许导入该歌曲".into()));
            }
            response_id(item, "songId")?;
            check.body["data"][0]["songId"].take()
        };
        let file_type = query.get("fileType").unwrap_or("mp3");
        let songs = json!([{
            "songId": song_id,
            "bitrate": query.get("bitrate").unwrap_or(""),
            "song": song,
            "artist": query.get("artist").filter(|s| !s.is_empty()).unwrap_or("未知"),
            "album": query.get("album").filter(|s| !s.is_empty()).unwrap_or("未知"),
            "fileName": format!("{song}.{file_type}")
        }]);
        checked(
            operation
                .request(
                    "/api/cloud/user/song/import",
                    json!({ "uploadType": 0, "songs": songs.to_string() }),
                    query.to_option(CryptoType::default()),
                )
                .await,
            "云盘歌曲导入失败",
        )
    }
}
