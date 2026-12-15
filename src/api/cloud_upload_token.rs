use super::Query;
use super::cloud::{CloudFile, file_size, needs_upload};
use crate::error::{NcmError, Result};
use crate::request::{ApiClient, ApiResponse, CryptoType};
use crate::upload::{NosObject, check_nos_body, checked, required, response_id};
use http::{HeaderValue, Uri};
use serde_json::{Value, json};

const BUCKET: &str = "jd-musicrep-privatecloud-audio-public";

impl ApiClient {
    /// 获取客户端直传凭据和 LBS 上传地址，对应 Node.js module/cloud_upload_token.js。
    /// 需要 `md5`、`fileSize`、`filename`，可选 `bitrate`。返回的 `data.uploadToken`
    /// 为敏感信息，请勿记录日志。此方法不上传文件，也不发布歌曲。
    pub async fn cloud_upload_token(&self, query: &Query) -> Result<ApiResponse> {
        let file = CloudFile::from_query(query)?;
        let size = file_size(query, "fileSize")?;
        let operation = self.operation(query);
        let check = checked(
            operation
                .check_cloud_file(query, file.md5, size, "", "0")
                .await,
            "云盘上传检查失败",
        )?;
        let need_upload = needs_upload(&check)?;
        let grant = operation.cloud_storage_grant(query, &file).await?;
        let resource_id = response_id(&grant, "resourceId")?;
        let object = NosObject::parse(&grant)?;
        let url = operation.cloud_upload_url(object.key).await?;
        Ok(ApiResponse {
            status: 200,
            body: json!({
                "code": 200,
                "data": {
                    "needUpload": need_upload,
                    "songId": check.body["songId"],
                    "uploadToken": grant["token"],
                    "objectKey": object.key,
                    "resourceId": resource_id,
                    "uploadUrl": url,
                    "bucket": BUCKET,
                    "md5": file.md5,
                    "fileSize": size,
                    "filename": file.filename
                }
            }),
            cookie: check.cookie,
        })
    }

    /// 仅执行直传检查，需要 `md5` 和 `fileSize`。
    pub async fn cloud_upload_token_check(&self, query: &Query) -> Result<ApiResponse> {
        self.check_cloud_file(
            query,
            required(query, "md5")?,
            file_size(query, "fileSize")?,
            "",
            "0",
        )
        .await
    }

    /// 仅分配实际传输使用的 NOS 凭据，需要 `filename` 和 `md5`。
    pub async fn cloud_upload_token_alloc(&self, query: &Query) -> Result<ApiResponse> {
        let file = CloudFile::from_query(query)?;
        self.allocate_cloud_file(query, &file, BUCKET, CryptoType::Weapi)
            .await
    }

    async fn cloud_storage_grant(&self, query: &Query, file: &CloudFile<'_>) -> Result<Value> {
        let mut response = checked(
            self.allocate_cloud_file(query, file, BUCKET, CryptoType::Weapi)
                .await,
            "云盘上传凭据申请失败",
        )?;
        Ok(response.body["result"].take())
    }

    async fn cloud_upload_url(&self, object_key: &str) -> Result<String> {
        let request = self.client.get(format!(
            "https://wanproxy.127.net/lbs?version=1.0&bucketname={BUCKET}"
        ))?;
        let response = self.direct(request).await?;
        let invalid = || NcmError::Unknown("无效的 LBS 上传地址".into());
        let lbs: Value = serde_json::from_slice(response.body()).map_err(|_| invalid())?;
        if lbs.get("code").is_some() && ApiResponse::business_code_in(&lbs) != Some(200) {
            return Err(invalid());
        }
        let base = lbs["upload"][0].as_str().ok_or_else(invalid)?;
        let uri = base.parse::<Uri>().map_err(|_| invalid())?;
        if !matches!(uri.scheme_str(), Some("http" | "https"))
            || uri.host().is_none()
            || uri.query().is_some()
            || base.contains(['@', '#'])
        {
            return Err(invalid());
        }
        Ok(format!(
            "{}/{BUCKET}/{}?offset=0&complete=true&version=1.0",
            base.trim_end_matches('/'),
            urlencoding::encode(object_key)
        ))
    }

    pub(super) async fn upload_cloud_bytes(
        &self,
        query: &Query,
        file: &CloudFile<'_>,
        data: Vec<u8>,
        mime: HeaderValue,
    ) -> Result<()> {
        let size = data.len();
        let grant = self.cloud_storage_grant(query, file).await?;
        let object = NosObject::parse(&grant)?;
        let url = self.cloud_upload_url(object.key).await?;
        let request = self
            .client
            .post(url)?
            .header("x-nos-token", object.token)?
            .header("Content-MD5", file.md5)?
            .header("Content-Type", mime)?
            .header("Content-Length", data.len().to_string())?
            .body(data);
        let response = self.direct(request).await?;
        check_nos_body(response.body(), size)
    }
}
