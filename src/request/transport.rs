//! 每个 HTTP 交换的连接、响应头和完整正文共用同一个期限。
use super::ApiClient;
use crate::error::{NcmError, Result};
use crate::util::config::{WEB_REFERER, choose_user_agent};
use bytes::Bytes;
use http::header::{HeaderMap, HeaderValue, REFERER, USER_AGENT};
use std::time::Duration;

/// 非 API 网关的直连请求（易盾 token、NOS 上传、网页抓取、听歌识曲）的基础请求头。
///
/// cyper 只在请求未带同名头时才补注入 client 的默认头，所以库发出的每个请求都显式
/// 设置 UA 与 Referer，请求特征不随调用方 client 的配置变化。
pub(crate) fn direct_request_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        USER_AGENT,
        HeaderValue::from_static(choose_user_agent("weapi", "pc")),
    );
    headers.insert(REFERER, HeaderValue::from_static(WEB_REFERER));
    headers
}

impl ApiClient {
    pub(super) async fn exchange(
        &self,
        request: cyper::RequestBuilder,
        timeout: Duration,
    ) -> Result<http::Response<Bytes>> {
        // 前置异步步骤后、每个 NOS 请求或上传分块发送前也检查，不能跨账号推进。
        self.shared.ensure_current(self.operation_epoch)?;
        #[cfg(test)]
        let request = crate::test_http::route(request.build(), self.test_origin.as_deref());
        #[cfg(not(test))]
        let request = request.build();
        compio::time::timeout(timeout, async {
            let mut response = self.client.execute(request).await?;
            let status = response.status();
            let version = response.version();
            let headers = std::mem::take(response.headers_mut());
            let mut result = http::Response::new(response.bytes().await?);
            *result.status_mut() = status;
            *result.version_mut() = version;
            *result.headers_mut() = headers;
            Ok(result)
        })
        .await
        .map_err(|_| NcmError::Timeout { timeout })?
    }

    /// 直连不使用 API 网关的特殊业务状态映射。
    pub(crate) async fn direct(
        &self,
        request: cyper::RequestBuilder,
    ) -> Result<http::Response<Bytes>> {
        let response = self
            .exchange(request.headers(direct_request_headers()), self.timeout)
            .await?;
        if !response.status().is_success() {
            return Err(NcmError::Api {
                code: i64::from(response.status().as_u16()),
                msg: "Direct HTTP request failed".into(),
            });
        }
        Ok(response)
    }
}
