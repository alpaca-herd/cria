//! 保留原始业务码与网关兼容状态的区别。
use super::ApiResponse;
use super::prepare::Decoder;
use super::session::{RequestScope, SharedState};
use crate::crypto;
use crate::error::{NcmError, Result};
use serde_json::Value;
use std::sync::LazyLock;

/// Cookie Domain 移除正则（编译一次，全局复用）
static DOMAIN_REGEX: LazyLock<regex_lite::Regex> =
    LazyLock::new(|| regex_lite::Regex::new(r"\s*Domain=[^;]+;?").unwrap());

pub(super) fn finish(
    shared: &SharedState,
    scope: &RequestScope,
    decoder: Decoder,
    response: http::Response<bytes::Bytes>,
) -> Result<ApiResponse> {
    // 处理响应 cookie
    let resp_cookies: Vec<String> = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .map(|s| {
            // 移除 Domain 属性
            DOMAIN_REGEX.replace_all(s, "").to_string()
        })
        .collect();
    let status = i64::from(response.status().as_u16());
    let session = if matches!(decoder, Decoder::Xeapi) {
        let text = |name: &str| {
            response
                .headers()
                .get(name)?
                .to_str()
                .ok()
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        text("x-encr-ssid").zip(text("x-encr-sskey"))
    } else {
        None
    };
    let bytes = response.body();
    let body = match decoder {
        Decoder::Xeapi => crypto::xeapi_res_decrypt(bytes)
            .or_else(|error| serde_json::from_slice(bytes).map_err(|_| error)),
        Decoder::Gateway(encrypted) => decode_response_body(bytes, encrypted),
    };
    // Cookie 由 HTTP 响应头下发；畸形正文不能建立新的 xeapi 会话。
    shared.commit(
        scope,
        status,
        &resp_cookies,
        session.filter(|_| body.is_ok()),
    );
    response_from_body(status, body?, resp_cookies)
}

impl ApiResponse {
    /// 原始业务码（整数或十进制字符串）。特殊业务码不会被替换为 200。
    pub fn business_code(&self) -> Option<i64> {
        Self::business_code_in(&self.body)
    }

    /// 从聚合响应的一个子结果中读取业务码，规则与 [`Self::business_code`] 相同。
    pub fn business_code_in(body: &Value) -> Option<i64> {
        let code = body.get("code")?;
        code.as_i64().or_else(|| code.as_str()?.trim().parse().ok())
    }

    /// 仅当状态和原始业务码均为 200 时继续。适用于要求明确成功的多步骤操作，
    /// 不用于扫码轮询等自定义状态协议。
    pub fn require_success(&self) -> Result<()> {
        let code = self.business_code();
        if self.status == 200 && code == Some(200) {
            return Ok(());
        }
        let failure = code.filter(|&c| c != 200).unwrap_or(if self.status == 200 {
            502
        } else {
            self.status
        });
        Err(self.api_error(failure))
    }

    fn api_error(&self, code: i64) -> NcmError {
        let msg = ["msg", "message"]
            .into_iter()
            .find_map(|key| self.body.get(key)?.as_str().filter(|msg| !msg.is_empty()))
            .unwrap_or("Unknown error");
        NcmError::from_api(code, msg.to_owned())
    }

    /// 聚合步骤失败时保留正文与响应 cookie，不让归一化后的 200 掩盖错误。
    pub(crate) fn into_failed_step(mut self) -> Self {
        if self.status == 200 {
            self.status = self
                .business_code()
                .filter(|code| (400..600).contains(code))
                .unwrap_or(502);
        }
        self
    }
}

/// 加密回包解密失败时与上游一致退回原文：服务端的错误回包常是未加密的明文 JSON。
pub(super) fn decode_response_body(bytes: &[u8], encrypted: bool) -> Result<Value> {
    if encrypted {
        crypto::eapi_res_decrypt_bytes(bytes)
            .or_else(|error| serde_json::from_slice(bytes).map_err(|_| error))
    } else {
        serde_json::from_slice(bytes)
            .map_err(|source| NcmError::response_decode("plain", bytes.len(), source))
    }
}

pub(super) fn response_from_body(
    status_code: i64,
    body: Value,
    cookie: Vec<String>,
) -> Result<ApiResponse> {
    let status = match ApiResponse::business_code_in(&body).unwrap_or(status_code) {
        // 与 MFC 的兼容状态映射一致，但不改写原始 body.code。
        201 | 302 | 400 | 502 | 800..=803 => 200,
        code @ 100..=599 => code,
        _ => 400,
    };
    let answer = ApiResponse {
        status,
        body,
        cookie,
    };
    if status != 200 {
        return Err(answer.api_error(status));
    }
    Ok(answer)
}
