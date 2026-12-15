//! 上传共用的参数、NOS 凭据和图片传输。业务接口与独立步骤仍在 `api` 下。
use crate::api::Query;
use crate::error::{NcmError, Result};
use crate::request::{ApiClient, ApiResponse, CryptoType};
use http::HeaderValue;
use serde_json::{Value, json};

pub(crate) fn required<'a>(query: &'a Query, key: &str) -> Result<&'a str> {
    query
        .get(key)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| NcmError::InvalidParam(format!("缺少上传参数 {key}")))
}

pub(crate) fn file_type(
    name: &str,
    data: &[u8],
    mimetype: Option<&str>,
    default: &'static str,
) -> Result<HeaderValue> {
    if name.trim().is_empty() || data.is_empty() {
        return Err(NcmError::InvalidParam("文件名和文件内容不能为空".into()));
    }
    let mime = mimetype.filter(|s| !s.trim().is_empty()).unwrap_or(default);
    HeaderValue::from_str(mime).map_err(|_| NcmError::InvalidParam("无效的文件 MIME 类型".into()))
}

pub(crate) fn split_name(name: &str) -> (&str, &str) {
    name.rsplit_once('.')
        .filter(|(_, ext)| !ext.is_empty())
        .unwrap_or((name, "mp3"))
}

pub(crate) fn upload_name(stem: &str) -> Result<String> {
    let name: String = stem
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if c == '.' { '_' } else { c })
        .collect();
    if name.is_empty() {
        return Err(NcmError::InvalidParam("缺少上传文件名".into()));
    }
    Ok(name)
}

/// 上传错误可能含有凭据；仅保留业务码和出错阶段，不拼接响应正文或服务端消息。
pub(crate) fn checked(result: Result<ApiResponse>, stage: &'static str) -> Result<ApiResponse> {
    result
        .and_then(|response| {
            response.require_success()?;
            Ok(response)
        })
        .map_err(|error| match error {
            NcmError::Api { code, .. } => NcmError::from_api(code, stage.into()),
            NcmError::InvalidParam(_) => NcmError::InvalidParam(stage.into()),
            NcmError::AuthRequired(_) => NcmError::AuthRequired(stage.into()),
            NcmError::RateLimited(_) => NcmError::RateLimited(stage.into()),
            other => other,
        })
}

pub(crate) fn response_id<'a>(object: &'a Value, key: &str) -> Result<&'a Value> {
    object
        .get(key)
        .filter(|id| {
            id.as_u64().is_some_and(|n| n > 0)
                || id
                    .as_str()
                    .is_some_and(|s| !s.trim().is_empty() && s.trim() != "0")
        })
        .ok_or_else(|| NcmError::Unknown(format!("上传响应缺少有效的 {key}")))
}

pub(crate) struct NosObject<'a> {
    pub(crate) key: &'a str,
    pub(crate) token: HeaderValue,
}

impl<'a> NosObject<'a> {
    pub(crate) fn parse(result: &'a Value) -> Result<Self> {
        let field = |key: &str| {
            result[key]
                .as_str()
                .filter(|value| !value.trim().is_empty())
                .ok_or_else(|| NcmError::Unknown(format!("NOS 响应缺少 {key}")))
        };
        let key = field("objectKey")?;
        let mut token = HeaderValue::from_str(field("token")?)
            .map_err(|_| NcmError::Unknown("NOS 凭据无效".into()))?;
        token.set_sensitive(true);
        Ok(Self { key, token })
    }
}

/// NOS 可以只回 HTTP 状态或 offset 等传输信息；若明确给出业务状态，不能忽略失败。
pub(crate) fn check_nos_body(body: &[u8], expected_bytes: usize) -> Result<()> {
    if body.trim_ascii().is_empty() {
        return Ok(());
    }
    let result: Value = serde_json::from_slice(body)
        .map_err(|_| NcmError::Unknown("NOS 上传响应格式无效".into()))?;
    if !result.is_object()
        || !result["error"].is_null()
        || !result["Error"].is_null()
        || (result.get("code").is_some() && ApiResponse::business_code_in(&result) != Some(200))
    {
        return Err(NcmError::Unknown("NOS 上传失败".into()));
    }
    // 只返回状态码的节点仍可用；若同时返回两个长度，两者都必须匹配。
    for field in ["offset", "size"] {
        if let Some(value) = result.get(field) {
            let bytes = value.as_u64().or_else(|| value.as_str()?.parse().ok());
            if bytes != Some(expected_bytes as u64) {
                return Err(NcmError::Unknown(format!(
                    "NOS 上传回执 {field} 与实际字节数不符"
                )));
            }
        }
    }
    Ok(())
}

impl ApiClient {
    /// 对应 Node.js plugins/upload.js。头像、歌单和声音封面共用同一条上传路径。
    pub(crate) async fn upload_image(
        &self,
        query: &Query,
        name: &str,
        data: Vec<u8>,
        mimetype: Option<&str>,
    ) -> Result<ApiResponse> {
        let mime = file_type(name, &data, mimetype, "image/jpeg")?;
        let size = data.len();
        let allocation = checked(
            self.request(
                "/api/nos/token/alloc",
                json!({
                    "bucket": "yyimgs",
                    "ext": "jpg",
                    "filename": name,
                    "local": false,
                    "nos_product": 0,
                    "return_body": "{\"code\":200,\"size\":\"$(ObjectSize)\"}",
                    "type": "other"
                }),
                query.to_option(CryptoType::Weapi),
            )
            .await,
            "图片上传凭据申请失败",
        )?;
        let result = &allocation.body["result"];
        let object = NosObject::parse(result)?;
        let id = response_id(result, "docId")?;
        let url = format!(
            "https://nosup-hz1.127.net/yyimgs/{}?offset=0&complete=true&version=1.0",
            object.key
        );
        let response = self
            .direct(
                self.client
                    .post(url)?
                    .header("x-nos-token", object.token)?
                    .header("Content-Type", mime)?
                    .body(data),
            )
            .await?;
        check_nos_body(response.body(), size)?;
        Ok(ApiResponse {
            status: 200,
            body: json!({
                "code": 200,
                "imgId": id,
                "url_pre": format!("https://p1.music.126.net/{}", object.key)
            }),
            cookie: allocation.cookie,
        })
    }
}

#[cfg(test)]
mod tests;
