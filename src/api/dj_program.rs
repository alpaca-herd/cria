use super::Query;
use crate::error::Result;
/// 电台节目列表
/// 对应 Node.js module/dj_program.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::{Value, json};

fn payload(query: &Query) -> Result<Value> {
    let asc = query.strict_bool("asc", false)?;
    Ok(json!({
        "radioId": query.get("rid").unwrap_or("0"),
        "limit": query.get_i64("limit", 30),
        "offset": query.get_i64("offset", 0),
        "asc": asc
    }))
}

impl ApiClient {
    /// 电台节目列表
    /// 对应 /dj/program。`asc` 只接受 `true`/`1`、`false`/`0`，省略时为 `false`。
    pub async fn dj_program(&self, query: &Query) -> Result<ApiResponse> {
        let data = payload(query)?;
        self.request(
            "/api/dj/program/byradio",
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}

#[cfg(test)]
mod tests;
