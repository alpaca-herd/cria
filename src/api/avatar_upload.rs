use super::Query;
use crate::error::Result;
use crate::request::{ApiClient, ApiResponse, CryptoType};
use crate::upload::checked;
use serde_json::json;

impl ApiClient {
    /// 上传头像，图片文件名和 MIME 类型可由 `img_name`、`img_mimetype` 指定。
    /// 对应 Node.js module/avatar_upload.js；保留 CRIA 顶层 `imgId` 和 `url_pre`。
    pub async fn avatar_upload(&self, query: &Query, img_data: Vec<u8>) -> Result<ApiResponse> {
        let operation = self.operation(query);
        let mut picture = operation
            .upload_image(
                query,
                query.get("img_name").unwrap_or("avatar.jpg"),
                img_data,
                query.get("img_mimetype"),
            )
            .await?;
        let mut update = checked(
            operation
                .request(
                    "/api/user/avatar/upload/v1",
                    json!({ "imgid": picture.body["imgId"] }),
                    query.to_option(CryptoType::default()),
                )
                .await,
            "头像更新失败",
        )?;
        update.body["imgId"] = picture.body["imgId"].take();
        update.body["url_pre"] = picture.body["url_pre"].take();
        Ok(update)
    }
}
