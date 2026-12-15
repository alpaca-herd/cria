//! 公开请求入口。请求准备、网络期限、会话提交与业务结果分别处理。
mod preflight;
mod prepare;
mod response;
mod session;
mod transport;
pub(crate) use transport::direct_request_headers;

use crate::error::{NcmError, Result};
use crate::util::device::generate_device_id;
use http::header::{HeaderMap, HeaderValue};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use session::SharedState;
use std::sync::Arc;
use std::time::Duration;

/// 安全创建 HeaderValue，无效字符会被过滤
fn header_value(s: &str) -> HeaderValue {
    HeaderValue::from_str(s).unwrap_or_else(|_| {
        // 过滤掉非 ASCII 可见字符
        let safe: String = s
            .chars()
            .filter(|c| c.is_ascii() && !c.is_ascii_control())
            .collect();
        HeaderValue::from_str(&safe).unwrap_or_else(|_| HeaderValue::from_static(""))
    })
}

fn api_endpoint(uri: &str) -> Result<&str> {
    uri.strip_prefix("/api/")
        .filter(|endpoint| !endpoint.is_empty())
        .ok_or_else(|| {
            NcmError::InvalidParam("API URI must start with /api/ and name an endpoint".to_string())
        })
}

/// 加密类型
#[derive(Debug, Clone, PartialEq, Default)]
pub enum CryptoType {
    Weapi,
    #[default]
    Eapi,
    Linuxapi,
    /// 安卓客户端新协议（上游 xeapi）
    Xeapi,
    Api, // 明文
}

impl CryptoType {
    pub fn as_str(&self) -> &str {
        match self {
            CryptoType::Weapi => "weapi",
            CryptoType::Eapi => "eapi",
            CryptoType::Linuxapi => "linuxapi",
            CryptoType::Xeapi => "xeapi",
            CryptoType::Api => "api",
        }
    }
}

impl From<&str> for CryptoType {
    fn from(s: &str) -> Self {
        match s {
            "weapi" => CryptoType::Weapi,
            "linuxapi" => CryptoType::Linuxapi,
            "xeapi" => CryptoType::Xeapi,
            "api" => CryptoType::Api,
            _ => CryptoType::Eapi,
        }
    }
}

/// 请求选项
#[derive(Debug, Clone, Default)]
pub struct RequestOption {
    pub crypto: CryptoType,
    pub cookie: Option<String>,
    pub ua: Option<String>,
    pub real_ip: Option<String>,
    pub random_cn_ip: bool,
    pub e_r: Option<bool>,
    pub domain: Option<String>,
    /// 为 true 时请求前实时获取易盾反作弊 token，放入 X-antiCheatToken
    pub check_token: bool,
    /// 覆盖请求 cookie 中的字段（如 scrobble 的 os=osx、vivid 的安卓客户端版本）
    pub cookie_overrides: Vec<(&'static str, &'static str)>,
}

/// API 响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiResponse {
    pub status: i64,
    pub body: Value,
    #[serde(default)]
    pub cookie: Vec<String>,
}

/// API 客户端
///
/// 克隆共享登录态；设备 ID、匿名 token 与超时按值复制。切换设备后不复用旧设备注册和会话。
#[derive(Debug, Clone)]
pub struct ApiClient {
    pub(crate) client: cyper::Client,
    anonymous_token: Option<String>,
    device_id: String,
    /// 单次 API 请求从发送到完整读取 body 的总 deadline
    timeout: Duration,
    shared: Arc<SharedState>,
    operation_epoch: Option<u64>,
    #[cfg(test)]
    pub(crate) test_origin: Option<String>,
}

impl ApiClient {
    /// 复合调用只绑定一次。每个阶段仍使用同一登录代次内最新的响应 Cookie。
    pub(crate) fn operation(&self, query: &crate::Query) -> std::borrow::Cow<'_, Self> {
        if self.operation_epoch.is_some() || query.cookie.is_some() {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut client = self.clone();
        client.operation_epoch = Some(self.shared.epoch());
        std::borrow::Cow::Owned(client)
    }

    /// 默认请求 deadline，见 [`ApiClient::set_timeout`]。
    pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

    /// 使用外部提供的 Client 创建 API 客户端；设备 ID 随机生成，可用
    /// [`ApiClient::set_device_id`] 换成调用方持久化的值。
    pub fn new(cookie: Option<String>, client: cyper::Client) -> Self {
        let api = Self {
            client,
            anonymous_token: None,
            device_id: generate_device_id(),
            timeout: Self::DEFAULT_TIMEOUT,
            shared: Arc::default(),
            operation_epoch: None,
            #[cfg(test)]
            test_origin: None,
        };
        if let Some(cookie) = cookie {
            api.set_cookie(&cookie);
        }
        api
    }

    /// 设置单次 API 请求的总 deadline（连接、响应头与完整 body 共用）。
    ///
    /// 直连和每个上传分块分别计时。注册阶段（含等待其他克隆）单独计时，前置 token 请求另有 10 秒上限。
    pub fn set_timeout(&mut self, timeout: Duration) {
        self.timeout = timeout;
    }

    /// 整体替换会话 cookie（`k=v; k2=v2`）；空串等同 [`ApiClient::clear_cookie`]。
    ///
    /// 之后经本客户端发出、且未在 `Query` 里单独指定 cookie 的请求，响应的
    /// Set-Cookie 会自动合并进来；用 [`ApiClient::cookie`] 取出当前值持久化。
    pub fn set_cookie(&self, cookie: &str) {
        self.shared.replace(cookie);
    }

    /// 清空会话 cookie（登出）。清空前已发出的请求，其响应不会再写回 cookie。
    pub fn clear_cookie(&self) {
        self.shared.replace("");
    }

    /// 当前会话 cookie（Cookie 请求头格式）；未登录且没有服务端下发的 cookie 时为 `None`。
    pub fn cookie(&self) -> Option<String> {
        self.shared.cookie()
    }

    /// 会话 cookie 中某一项的原始值，例如用 `MUSIC_U` 判断是否已登录。
    pub fn cookie_value(&self, name: &str) -> Option<String> {
        self.shared.value(name)
    }

    /// 设置匿名 token
    pub fn set_anonymous_token(&mut self, token: String) {
        self.anonymous_token = Some(token);
    }

    /// 设置设备 ID（调用方持久化后传入，跨进程保持同一设备身份）
    pub fn set_device_id(&mut self, device_id: String) {
        self.device_id = device_id;
    }

    /// 当前设备 ID
    pub fn device_id(&self) -> &str {
        &self.device_id
    }

    /// 发起 API 请求；HTTP 发送到完整响应 body 共用 [`ApiClient::set_timeout`] 设置的 deadline。
    pub async fn request(
        &self,
        uri: &str,
        data: Value,
        options: RequestOption,
    ) -> Result<ApiResponse> {
        self.request_with_headers(uri, data, options, HeaderMap::new())
            .await
    }

    pub(crate) async fn request_with_headers(
        &self,
        uri: &str,
        data: Value,
        options: RequestOption,
        headers: HeaderMap,
    ) -> Result<ApiResponse> {
        let prepared = self.prepare(uri, data, options, headers).await?;
        let response = self.exchange(prepared.request, self.timeout).await?;
        response::finish(&self.shared, &prepared.scope, prepared.decoder, response)
    }
}

#[cfg(test)]
mod tests;
