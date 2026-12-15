use super::Query;
use crate::error::Result;
/// 评论统计数据
/// 对应 Node.js module/comment_info_list.js
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::json;

impl ApiClient {
    /// 评论统计数据
    /// 对应 /comment/info/list
    pub async fn comment_info_list(&self, query: &Query) -> Result<ApiResponse> {
        let type_id = query
            .resource_prefix()
            .and_then(|prefix| prefix.trim_end_matches('_').rsplit('_').next())
            .unwrap_or("0");

        let ids: Vec<String> = query
            .get_or("ids", "")
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let data = json!({
            "resourceType": type_id,
            "resourceIds": serde_json::to_string(&ids).unwrap()
        });
        self.request(
            "/api/resource/commentInfo/list",
            data,
            query.to_option(CryptoType::Weapi),
        )
        .await
    }
}
