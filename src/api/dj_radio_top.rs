use super::Query;
use crate::error::Result;
/// 电台排行榜获取
/// 对应 Node.js module/djRadio_top.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 电台排行榜获取
    /// 对应 /djRadio/top
    pub async fn dj_radio_top(&self, query: &Query) -> Result<ApiResponse> {
        let data = json!({
            "djRadioId": query.get_or("djRadioId", ""),
            "sortIndex": query.get_i64("sortIndex", 1),
            "dataGapDays": query.get_i64("dataGapDays", 7),
            "dataType": query.get_i64("dataType", 3)
        });
        self.request(
            "/api/expert/worksdata/works/top/get",
            data,
            query.to_option(CryptoType::default()),
        )
        .await
    }
}
