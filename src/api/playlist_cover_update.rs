use super::Query;
use crate::error::Result;
use crate::request::{ApiClient, ApiResponse, CryptoType};
use crate::upload::{checked, required};
use serde_json::{Value, json};

impl ApiClient {
    /// 使用已有的 `coverImgId` 更新歌单 `id` 的封面。
    /// 对应 Node.js module/playlist_cover_update.js 的更新步骤。
    pub async fn playlist_cover_update(&self, query: &Query) -> Result<ApiResponse> {
        let id = required(query, "id")?;
        let cover = required(query, "coverImgId")?;
        self.set_playlist_cover(query, id, &json!(cover)).await
    }

    /// 上传图片并更新歌单 `id` 的封面，返回 `data.imgId`、`data.url_pre` 和更新结果。
    /// 对应 Node.js module/playlist_cover_update.js。
    pub async fn playlist_cover_update_with_image(
        &self,
        query: &Query,
        image_name: &str,
        image_data: Vec<u8>,
        image_mimetype: Option<&str>,
    ) -> Result<ApiResponse> {
        let id = required(query, "id")?;
        let operation = self.operation(query);
        let mut picture = operation
            .upload_image(query, image_name, image_data, image_mimetype)
            .await?;
        let mut update = checked(
            operation
                .set_playlist_cover(query, id, &picture.body["imgId"])
                .await,
            "歌单封面更新失败",
        )?;
        if let Value::Object(fields) = &mut update.body {
            fields
                .entry("imgId")
                .or_insert_with(|| picture.body["imgId"].take());
            fields
                .entry("url_pre")
                .or_insert_with(|| picture.body["url_pre"].take());
        }
        let mut body = json!({ "code": 200 });
        body["data"] = update.body;
        update.body = body;
        Ok(update)
    }

    async fn set_playlist_cover(
        &self,
        query: &Query,
        id: &str,
        cover_id: &Value,
    ) -> Result<ApiResponse> {
        self.request(
            "/api/playlist/cover/update",
            json!({ "id": id, "coverImgId": cover_id }),
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}
