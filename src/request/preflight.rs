//! 网关请求前置操作，均使用同一传输层；不重试业务请求。
use super::direct_request_headers;
use super::{ApiClient, ApiResponse, header_value};
use crate::crypto;
use crate::error::{NcmError, Result};
use crate::util::config::{
    ANTI_CHEAT_TOKEN_URL, API_DOMAIN, WEB_REFERER, XEAPI_REGISTER_APPVER, XEAPI_USER_AGENT,
};
use http::header::{COOKIE, HeaderMap, HeaderValue, REFERER, USER_AGENT};
use serde_json::Value;
use std::sync::LazyLock;
use std::time::Duration;

/// 上游获取易盾 token 的超时
const ANTI_CHEAT_TOKEN_TIMEOUT: Duration = Duration::from_secs(10);
/// 易盾 JSONP 回包：null([状态码,时间戳,"token"])
static ANTI_CHEAT_TOKEN_REGEX: LazyLock<regex_lite::Regex> =
    LazyLock::new(|| regex_lite::Regex::new(r#"null\(\[(\d+),\d+,"([^"]+)"\]\)"#).unwrap());

impl ApiClient {
    /// 易盾反作弊 token（上游 register_checktoken_v3）。
    ///
    /// 上游的 v2 需在浏览器环境运行易盾 Watchman JS，原生客户端无法复现；
    /// v3 同为易盾为网易云签发的实时 token，失败时返回空串。
    pub(super) async fn anti_cheat_token(&self) -> String {
        let Ok(request) = self.client.get(ANTI_CHEAT_TOKEN_URL) else {
            return String::new();
        };
        let Ok(response) = self
            .exchange(
                request.headers(direct_request_headers()),
                self.timeout.min(ANTI_CHEAT_TOKEN_TIMEOUT),
            )
            .await
        else {
            return String::new();
        };
        let Ok(body) = std::str::from_utf8(response.body()) else {
            return String::new();
        };
        ANTI_CHEAT_TOKEN_REGEX
            .captures(body)
            .filter(|captures| &captures[1] == "200")
            .map(|captures| captures[2].to_string())
            .unwrap_or_default()
    }

    pub(super) async fn register_key(&self, device_id: &str) -> Result<crypto::XeapiPublicKey> {
        let nonce: String = (0..16)
            .map(|_| char::from(b'0' + rand::random_range(0..10u8)))
            .collect();
        let timestamp = chrono::Utc::now().timestamp_millis().to_string();
        let signature = crypto::xeapi_sign(&timestamp, &nonce);
        let form = [
            ("appVersion", XEAPI_REGISTER_APPVER),
            ("currentKeyVersion", ""),
            ("deviceId", device_id),
            ("nonce", &nonce),
            ("os", "android"),
            ("requestType", "active"),
            ("signature", &signature),
            ("t1", ""),
            ("t2", ""),
            ("timestamp", &timestamp),
            ("uid", ""),
        ];
        let body =
            serde_urlencoded::to_string(form).map_err(|e| NcmError::Unknown(e.to_string()))?;
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static(XEAPI_USER_AGENT));
        headers.insert(REFERER, HeaderValue::from_static(WEB_REFERER));
        headers.insert(
            http::header::CONTENT_TYPE,
            HeaderValue::from_static("application/x-www-form-urlencoded"),
        );
        if !device_id.is_empty() {
            headers.insert(
                COOKIE,
                header_value(&format!("deviceId={}", urlencoding::encode(device_id))),
            );
        }

        let request = self
            .client
            .post(format!("{API_DOMAIN}/api/bsr/sk/get"))?
            .headers(headers)
            .body(body);
        let bytes = self.exchange(request, self.timeout).await?.into_body();
        let response: Value = serde_json::from_slice(&bytes)
            .map_err(|source| NcmError::response_decode("xeapi key", bytes.len(), source))?;

        let code = ApiResponse::business_code_in(&response).unwrap_or(0);
        let data = &response["data"];
        let encrypted = data["encryptedData"].as_str().filter(|_| code == 200);
        let Some(encrypted) = encrypted else {
            return Err(NcmError::Api {
                code,
                msg: "xeapi public key request failed".to_string(),
            });
        };
        let response_timestamp = match &data["timestamp"] {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        if data["signature"].as_str() != Some(&crypto::xeapi_sign(&response_timestamp, &nonce)) {
            return Err(NcmError::Crypto(
                "xeapi public key response signature mismatch".to_string(),
            ));
        }

        crypto::xeapi_decrypt_public_key(encrypted)
    }
}
