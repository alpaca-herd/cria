use super::Query;
use crate::error::{NcmError, Result};
use crate::request::{ApiClient, ApiResponse, CryptoType};
use crate::upload::{
    NosObject, check_nos_body, checked, file_type, required, response_id, split_name, upload_name,
};
use bytes::Bytes;
use http::header::{ETAG, HeaderMap, HeaderValue};
use rand::RngExt;
use roxmltree::Document;
use serde_json::{Value, json};
use std::borrow::Cow;
use std::fmt::Write;

const PART_SIZE: usize = 10 * 1024 * 1024;

struct Voice<'a> {
    name: Cow<'a, str>,
    ext: &'a str,
    mime: HeaderValue,
    data: Bytes,
}

impl<'a> Voice<'a> {
    fn new(
        query: &'a Query,
        file_name: &'a str,
        data: Vec<u8>,
        mimetype: Option<&str>,
    ) -> Result<Self> {
        let mime = file_type(file_name, &data, mimetype, "audio/mpeg")?;
        for key in [
            "voiceListId",
            "categoryId",
            "secondCategoryId",
            "description",
        ] {
            required(query, key)?;
        }
        let (stem, ext) = split_name(file_name);
        let name = match query.get("songName").filter(|s| !s.trim().is_empty()) {
            Some(name) => Cow::Borrowed(name),
            None => Cow::Owned(upload_name(stem)?),
        };
        Ok(Self {
            name,
            ext,
            mime,
            data: Bytes::from(data),
        })
    }
}

impl ApiClient {
    /// 上传声音封面图片并返回 `imgId` 与 `url_pre`。
    /// 对应 Node.js module/voice_upload.js 的 `imgFile` 分支。
    pub async fn upload_voice_cover(
        &self,
        query: &Query,
        image_name: &str,
        image_data: Vec<u8>,
        image_mimetype: Option<&str>,
    ) -> Result<ApiResponse> {
        self.operation(query)
            .upload_image(query, image_name, image_data, image_mimetype)
            .await
    }

    /// 先上传新封面再上传声音，新图片优先于 `coverImgId`。
    pub async fn voice_upload_with_cover(
        &self,
        query: &Query,
        file_name: &str,
        file_data: Vec<u8>,
        file_mimetype: Option<&str>,
        cover_name: &str,
        cover_data: Vec<u8>,
        cover_mimetype: Option<&str>,
    ) -> Result<ApiResponse> {
        let operation = self.operation(query);
        let voice = Voice::new(query, file_name, file_data, file_mimetype)?;
        let cover = operation
            .upload_voice_cover(query, cover_name, cover_data, cover_mimetype)
            .await?;
        operation
            .submit_voice(query, voice, &cover.body["imgId"])
            .await
    }

    /// 上传音频，对应 Node.js module/voice_upload.js。
    /// 需要 `voiceListId`、`coverImgId`、`categoryId`、`secondCategoryId` 和 `description`。
    /// `songName` 默认取清理后的文件名；可选 `autoPublish`、`autoPublishText`、`privacy`、
    /// `publishTime`、`orderNo` 和逗号分隔的 `composedSongs`。
    pub async fn voice_upload(
        &self,
        query: &Query,
        file_name: &str,
        file_data: Vec<u8>,
        file_mimetype: Option<&str>,
    ) -> Result<ApiResponse> {
        let operation = self.operation(query);
        let voice = Voice::new(query, file_name, file_data, file_mimetype)?;
        let cover = required(query, "coverImgId")?;
        operation.submit_voice(query, voice, &json!(cover)).await
    }

    async fn submit_voice(
        &self,
        query: &Query,
        voice: Voice<'_>,
        cover_id: &Value,
    ) -> Result<ApiResponse> {
        let allocation = checked(
            self.request(
                "/api/nos/token/alloc",
                json!({
                    "bucket": "ymusic",
                    "ext": voice.ext.to_ascii_lowercase(),
                    "filename": voice.name,
                    "local": false,
                    "nos_product": 0,
                    "type": "other"
                }),
                query.to_option(CryptoType::Weapi),
            )
            .await,
            "声音上传凭据申请失败",
        )?;
        let result = &allocation.body["result"];
        let object = NosObject::parse(result)?;
        let doc_id = response_id(result, "docId")?;
        self.upload_voice_parts(&object, voice.mime, voice.data, PART_SIZE)
            .await?;

        let data = voice_metadata(query, &voice.name, doc_id, cover_id).to_string();
        // 仅这两个 API 请求携带本次声音的 NOS 凭据，不修改客户端的默认请求头。
        let mut headers = HeaderMap::new();
        headers.insert("x-nos-token", object.token);
        checked(
            self.request_with_headers(
                "/api/voice/workbench/voice/batch/upload/preCheck",
                json!({ "dupkey": generate_dupkey(), "voiceData": data }),
                query.to_option(CryptoType::default()),
                headers.clone(),
            )
            .await,
            "声音发布预检查失败",
        )?;
        let mut published = checked(
            self.request_with_headers(
                "/api/voice/workbench/voice/batch/upload/v2",
                json!({ "dupkey": generate_dupkey(), "voiceData": data }),
                query.to_option(CryptoType::default()),
                headers,
            )
            .await,
            "声音发布失败",
        )?;
        let mut body = json!({ "code": 200 });
        body["data"] = published.body["data"].take();
        published.body = body;
        Ok(published)
    }

    async fn upload_voice_parts(
        &self,
        object: &NosObject<'_>,
        mime: HeaderValue,
        data: Bytes,
        part_size: usize,
    ) -> Result<()> {
        let url = format!(
            "https://ymusic.nos-hz.163yun.com/{}",
            urlencoding::encode(object.key)
        );
        let init = self
            .direct(
                self.client
                    .post(format!("{url}?uploads"))?
                    .header("x-nos-token", object.token.clone())?
                    .header("X-Nos-Meta-Content-Type", mime.clone())?,
            )
            .await?;
        let upload_id = multipart_id(init.body())?;
        let size = data.len();
        let mut xml = String::from("<CompleteMultipartUpload>");
        for (index, start) in (0..data.len()).step_by(part_size).enumerate() {
            let number = index + 1;
            let chunk = data.slice(start..(start + part_size).min(data.len()));
            let part_size = chunk.len();
            let part = self
                .direct(
                    self.client
                        .put(format!("{url}?partNumber={number}&uploadId={upload_id}"))?
                        .header("x-nos-token", object.token.clone())?
                        .header("Content-Type", mime.clone())?
                        .body(chunk),
                )
                .await?;
            check_nos_body(part.body(), part_size)?;
            append_part(&mut xml, number, part.headers())?;
        }
        drop(data);
        xml.push_str("</CompleteMultipartUpload>");
        let complete = self
            .direct(
                self.client
                    .post(format!("{url}?uploadId={upload_id}"))?
                    .header("Content-Type", "text/plain;charset=UTF-8")?
                    .header("X-Nos-Meta-Content-Type", mime)?
                    .header("x-nos-token", object.token.clone())?
                    .body(xml),
            )
            .await?;
        // NOS 可能先返回 HTTP 200，再在 XML 中报告合并失败。
        let body = xml_bytes(complete.body());
        if body.starts_with(b"<") {
            multipart_result(body, "CompleteMultipartUploadResult")?;
            Ok(())
        } else {
            // 只有 XML 使用去 BOM 的正文；仅含 BOM 的非空畸形回执必须被拒绝。
            check_nos_body(complete.body(), size)
        }
    }
}

fn multipart_result<'a>(body: &'a [u8], expected: &str) -> Result<Document<'a>> {
    let invalid = || NcmError::Unknown("NOS 分块上传响应无效或上传失败".into());
    let text = std::str::from_utf8(body).map_err(|_| invalid())?;
    let doc = Document::parse(text).map_err(|_| invalid())?;
    let root = doc.root_element();
    if root.tag_name().name() != expected
        || root
            .descendants()
            .any(|node| node.tag_name().name() == "Error")
    {
        return Err(invalid());
    }
    Ok(doc)
}

fn xml_bytes(body: &[u8]) -> &[u8] {
    let body = body.trim_ascii();
    body.strip_prefix(b"\xef\xbb\xbf")
        .unwrap_or(body)
        .trim_ascii_start()
}

fn multipart_id(body: &[u8]) -> Result<String> {
    let doc = multipart_result(xml_bytes(body), "InitiateMultipartUploadResult")?;
    let mut ids = doc
        .root_element()
        .children()
        .filter(|node| node.tag_name().name() == "UploadId");
    let id = ids
        .next()
        .filter(|node| node.children().count() == 1 && ids.next().is_none())
        .and_then(|node| node.text())
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| NcmError::Unknown("NOS 未返回有效的 UploadId".into()))?;
    Ok(urlencoding::encode(id).into_owned())
}

fn append_part(xml: &mut String, number: usize, headers: &HeaderMap) -> Result<()> {
    let etag = headers
        .get(ETAG)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.trim_matches('"').trim().is_empty())
        .ok_or_else(|| NcmError::Unknown(format!("NOS 分块 {number} 缺少有效的 ETag")))?;
    write!(xml, "<Part><PartNumber>{number}</PartNumber><ETag>").unwrap();
    for c in etag.chars() {
        match c {
            '&' => xml.push_str("&amp;"),
            '<' => xml.push_str("&lt;"),
            '>' => xml.push_str("&gt;"),
            _ => xml.push(c),
        }
    }
    xml.push_str("</ETag></Part>");
    Ok(())
}

fn voice_metadata(query: &Query, name: &str, doc_id: &Value, cover_id: &Value) -> Value {
    let composed: Vec<&str> = query
        .get("composedSongs")
        .filter(|s| !s.is_empty())
        .map(|s| s.split(',').collect())
        .unwrap_or_default();
    json!([{
        "name": name,
        "autoPublish": query.get("autoPublish") == Some("1"),
        "autoPublishText": query.get("autoPublishText").unwrap_or(""),
        "description": query.get("description"),
        "voiceListId": query.get("voiceListId"),
        "coverImgId": cover_id,
        "dfsId": doc_id,
        "categoryId": query.get("categoryId"),
        "secondCategoryId": query.get("secondCategoryId"),
        "composedSongs": composed,
        "privacy": query.get("privacy") == Some("1"),
        "publishTime": query.get_i64("publishTime", 0),
        "orderNo": query.get_i64("orderNo", 1)
    }])
}

/// 生成 UUID v4 格式的 dupkey。
fn generate_dupkey() -> String {
    let digits = b"0123456789abcdef";
    let mut rng = rand::rng();
    let mut key = String::with_capacity(36);
    for i in 0..36 {
        let byte = match i {
            8 | 13 | 18 | 23 => b'-',
            14 => b'4',
            19 => digits[rng.random_range(8..12)],
            _ => digits[rng.random_range(0..16)],
        };
        key.push(char::from(byte));
    }
    key
}

#[cfg(test)]
mod tests;
