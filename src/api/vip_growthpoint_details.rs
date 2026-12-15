use super::Query;
use crate::error::Result;
/// 会员成长值领取记录
/// 对应 Node.js module/vip_growthpoint_details.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 会员成长值领取记录
    /// 对应 /vip/growthpoint/details
    pub async fn vip_growthpoint_details(&self, query: &Query) -> Result<ApiResponse> {
        let data = json!({
            "limit": query.get_i64("limit", 20),
            "offset": query.get_i64("offset", 0)
        });
        self.request(
            "/api/vipnewcenter/app/level/growth/details",
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}
