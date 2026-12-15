use super::Query;
use crate::error::{NcmError, Result};
use crate::request::{ApiClient, ApiResponse, CryptoType};
use crate::upload::{checked, file_type, required, response_id, split_name, upload_name};
use md5::{Digest, Md5};
use serde_json::{Value, json};

pub(super) struct CloudFile<'a> {
    pub(super) filename: &'a str,
    pub(super) md5: &'a str,
    name: String,
    ext: String,
}

impl<'a> CloudFile<'a> {
    fn new(filename: &'a str, md5: &'a str) -> Result<Self> {
        let (stem, ext) = split_name(filename);
        Ok(Self {
            filename,
            md5,
            name: upload_name(stem)?,
            ext: ext.to_ascii_lowercase(),
        })
    }

    pub(super) fn from_query(query: &'a Query) -> Result<Self> {
        Self::new(required(query, "filename")?, required(query, "md5")?)
    }
}

pub(super) fn file_size(query: &Query, key: &str) -> Result<u64> {
    required(query, key)?
        .parse::<u64>()
        .ok()
        .filter(|&size| size > 0)
        .ok_or_else(|| NcmError::InvalidParam(format!("{key} 必须为正整数")))
}

pub(super) fn needs_upload(check: &ApiResponse) -> Result<bool> {
    response_id(&check.body, "songId")?;
    check.body["needUpload"]
        .as_bool()
        .ok_or_else(|| NcmError::Unknown("云盘检查响应缺少有效的 needUpload".into()))
}

impl ApiClient {
    /// 上传音频到云盘。对应 Node.js module/cloud.js + plugins/songUpload.js。
    /// 文件大小和 MD5 取自实际字节；不读取磁盘或解析媒体标签。可用 `song`、
    /// `artist`、`album`、`bitrate` 指定元数据，默认使用清理后的文件名、未知艺术家、
    /// 未知专辑和 999000。已存在的文件跳过实际传输，仍需提交信息并发布。
    pub async fn cloud(
        &self,
        query: &Query,
        file_name: &str,
        file_data: Vec<u8>,
        file_mimetype: Option<&str>,
    ) -> Result<ApiResponse> {
        let operation = self.operation(query);
        let mime = file_type(file_name, &file_data, file_mimetype, "audio/mpeg")?;
        let size = file_data.len() as u64;
        let md5 = hex::encode(Md5::digest(&file_data));
        let file = CloudFile::new(file_name, &md5)?;
        let mut check = checked(
            operation.check_cloud_file(query, &md5, size, "", "0").await,
            "云盘上传检查失败",
        )?;
        let need_upload = needs_upload(&check)?;

        // 空 bucket 分配的是提交歌曲所需的资源 ID，不是实际传输使用的 NOS 凭据。
        let resource = checked(
            operation
                .allocate_cloud_file(query, &file, "", CryptoType::default())
                .await,
            "云盘资源分配失败",
        )?;
        let resource_id = response_id(&resource.body["result"], "resourceId")?;
        if need_upload {
            operation
                .upload_cloud_bytes(query, &file, file_data, mime)
                .await?;
        } else {
            drop(file_data);
        }

        let info = operation
            .send_cloud_info(
                query,
                file.md5,
                file.filename,
                &file.name,
                &check.body["songId"],
                resource_id,
            )
            .await;
        let (_, published) = operation.publish_cloud_info(query, info).await?;
        if let (Value::Object(fields), Value::Object(extra)) = (&mut check.body, published.body) {
            fields.extend(extra);
        }
        Ok(check)
    }

    /// 云盘上传检查：传入 `md5`、字节数 `length`，可选 `bitrate`、`ext`、`songId`。
    pub async fn cloud_upload_check(&self, query: &Query) -> Result<ApiResponse> {
        self.check_cloud_file(
            query,
            required(query, "md5")?,
            file_size(query, "length")?,
            query.get("ext").unwrap_or(""),
            query.get("songId").unwrap_or("0"),
        )
        .await
    }

    pub(super) async fn check_cloud_file(
        &self,
        query: &Query,
        md5: &str,
        size: u64,
        ext: &str,
        song_id: &str,
    ) -> Result<ApiResponse> {
        self.request(
            "/api/cloud/upload/check",
            json!({
                "bitrate": query.get("bitrate").unwrap_or("999000"),
                "ext": ext,
                "length": size,
                "md5": md5,
                "songId": song_id,
                "version": 1
            }),
            query.to_option(CryptoType::default()),
        )
        .await
    }

    pub(super) async fn allocate_cloud_file(
        &self,
        query: &Query,
        file: &CloudFile<'_>,
        bucket: &str,
        crypto: CryptoType,
    ) -> Result<ApiResponse> {
        self.request(
            "/api/nos/token/alloc",
            json!({
                "bucket": bucket,
                "ext": file.ext,
                "filename": file.name,
                "local": false,
                "nos_product": 3,
                "type": "audio",
                "md5": file.md5
            }),
            query.to_option(crypto),
        )
        .await
    }

    /// 仅提交云盘信息：`md5`、`filename`、`songId`、`resourceId`。
    pub async fn cloud_upload_info(&self, query: &Query) -> Result<ApiResponse> {
        let filename = required(query, "filename")?;
        self.send_cloud_info(
            query,
            required(query, "md5")?,
            filename,
            split_name(filename).0,
            &json!(required(query, "songId")?),
            &json!(required(query, "resourceId")?),
        )
        .await
    }

    async fn send_cloud_info(
        &self,
        query: &Query,
        md5: &str,
        filename: &str,
        default_song: &str,
        song_id: &Value,
        resource_id: &Value,
    ) -> Result<ApiResponse> {
        let metadata = |key: &str| query.get(key).filter(|s| !s.trim().is_empty());
        self.request(
            "/api/upload/cloud/info/v2",
            json!({
                "md5": md5,
                "songid": song_id,
                "filename": filename,
                "song": metadata("song").unwrap_or(default_song),
                "album": metadata("album").unwrap_or("未知专辑"),
                "artist": metadata("artist").unwrap_or("未知艺术家"),
                "bitrate": query.get("bitrate").unwrap_or("999000"),
                "resourceId": resource_id
            }),
            query.to_option(CryptoType::default()),
        )
        .await
    }

    /// 仅发布云盘歌曲，`songId` 应取自信息提交的响应。
    pub async fn cloud_publish(&self, query: &Query) -> Result<ApiResponse> {
        self.publish_cloud_song(query, &json!(required(query, "songId")?))
            .await
    }

    pub(super) async fn publish_cloud_info(
        &self,
        query: &Query,
        info: Result<ApiResponse>,
    ) -> Result<(ApiResponse, ApiResponse)> {
        let info = checked(info, "云盘信息提交失败")?;
        let song_id = response_id(&info.body, "songId")?;
        let published = checked(
            self.publish_cloud_song(query, song_id).await,
            "云盘歌曲发布失败",
        )?;
        Ok((info, published))
    }

    async fn publish_cloud_song(&self, query: &Query, song_id: &Value) -> Result<ApiResponse> {
        self.request(
            "/api/cloud/pub/v2",
            json!({ "songid": song_id }),
            query.to_option(CryptoType::default()),
        )
        .await
    }
}

#[cfg(test)]
mod tests;
