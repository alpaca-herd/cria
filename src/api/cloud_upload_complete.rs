use super::Query;
use crate::error::Result;
use crate::request::{ApiClient, ApiResponse};
use serde_json::{Value, json};

impl ApiClient {
    /// 提交直传歌曲信息并发布，对应 Node.js module/cloud_upload_complete.js。
    /// 需要 `songId`、`resourceId`、`md5`、`filename`，发布使用信息提交返回的新 ID。
    pub async fn cloud_upload_complete(&self, query: &Query) -> Result<ApiResponse> {
        let operation = self.operation(query);
        let info = operation.cloud_upload_complete_info(query).await;
        let (mut info, mut published) = operation.publish_cloud_info(query, info).await?;
        if let Value::Object(fields) = &mut published.body {
            fields
                .entry("songId")
                .or_insert_with(|| info.body["songId"].take());
        }
        let mut body = json!({ "code": 200 });
        body["data"] = published.body;
        Ok(ApiResponse {
            status: 200,
            body,
            cookie: info.cookie,
        })
    }

    /// 仅提交直传歌曲信息，不发布。
    pub async fn cloud_upload_complete_info(&self, query: &Query) -> Result<ApiResponse> {
        self.cloud_upload_info(query).await
    }

    /// 仅发布直传歌曲，`songId` 应取自信息提交的响应。
    pub async fn cloud_upload_complete_pub(&self, query: &Query) -> Result<ApiResponse> {
        self.cloud_publish(query).await
    }
}
