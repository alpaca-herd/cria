use super::Query;
use crate::error::{NcmError, Result};
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::Arc;

#[derive(Debug, Serialize)]
struct TrackId {
    id: u64,
}

/// 一次歌单详情中的有序歌曲 ID。克隆共享列表，重新打开或刷新歌单时重新创建。
/// 不保存账号信息、曲目详情，也不在客户端内全局缓存。
#[derive(Clone, Debug)]
pub struct PlaylistSnapshot(Arc<Vec<TrackId>>);

fn track_ids(detail: &ApiResponse) -> Result<&[Value]> {
    detail.require_success()?;
    detail
        .body
        .pointer("/playlist/trackIds")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or_else(|| NcmError::Api {
            code: 502,
            msg: "Missing playlist.trackIds".into(),
        })
}

fn parse_ids(items: &[Value]) -> Result<Vec<TrackId>> {
    items
        .iter()
        .map(|item| {
            let value = &item["id"];
            value
                .as_u64()
                .or_else(|| value.as_str()?.parse().ok())
                .filter(|id| *id > 0)
                .map(|id| TrackId { id })
                .ok_or_else(|| NcmError::Api {
                    code: 502,
                    msg: "Invalid playlist track ID".into(),
                })
        })
        .collect()
}

fn window<T>(items: &[T], offset: usize, limit: usize) -> &[T] {
    let rest = items.get(offset..).unwrap_or_default();
    &rest[..limit.min(rest.len())]
}

impl PlaylistSnapshot {
    /// 从 [`ApiClient::playlist_detail`] 的回包构造，不把可能截断的 tracks 当作完整列表。
    pub fn from_detail(response: &ApiResponse) -> Result<Self> {
        Ok(Self(Arc::new(parse_ids(track_ids(response)?)?)))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl ApiClient {
    /// 从一次打开持有的快照取页，不再请求歌单详情。offset 从 0 起，limit 必须大于 0。
    pub async fn playlist_tracks_page(
        &self,
        snapshot: &PlaylistSnapshot,
        offset: usize,
        limit: usize,
        query: &Query,
    ) -> Result<ApiResponse> {
        if limit == 0 {
            return Err(NcmError::InvalidParam("limit must be positive".into()));
        }
        self.playlist_song_details(window(&snapshot.0, offset, limit), query)
            .await
    }

    /// 独立获取歌单的一页歌曲。对应 Node.js module/playlist_track_all.js。
    /// limit 缺省或为零时取 1000；超出末尾返回空页，不发空 ID 请求。
    pub async fn playlist_track_all(&self, query: &Query) -> Result<ApiResponse> {
        let parameter = |name: &str| -> Result<usize> {
            query.get(name).unwrap_or("0").parse().map_err(|_| {
                NcmError::InvalidParam(format!("{name} must be a non-negative integer"))
            })
        };
        let offset = parameter("offset")?;
        let limit = match parameter("limit")? {
            0 => 1000,
            limit => limit,
        };
        let operation = self.operation(query);
        let mut detail = operation.playlist_detail(query).await?;
        if detail.status != 200 || detail.business_code() != Some(200) {
            return Ok(detail.into_failed_step());
        }
        // 一次性调用仅解析这一页，避免为完整歌单额外分配快照。
        let ids = parse_ids(window(track_ids(&detail)?, offset, limit))?;
        drop(detail.body);
        let mut page = operation.playlist_song_details(&ids, query).await?;
        if !detail.cookie.is_empty() {
            detail.cookie.append(&mut page.cookie);
            page.cookie = detail.cookie;
        }
        Ok(page)
    }

    async fn playlist_song_details(&self, ids: &[TrackId], query: &Query) -> Result<ApiResponse> {
        if ids.is_empty() {
            return Ok(ApiResponse {
                status: 200,
                body: json!({"code": 200, "songs": [], "privileges": []}),
                cookie: Vec::new(),
            });
        }
        // 同一条路径的独立 song_detail 使用 weapi；分页仍沿用默认 eapi。
        self.request(
            "/api/v3/song/detail",
            json!({"c": serde_json::to_string(ids)?}),
            query.to_option(CryptoType::default()),
        )
        .await
    }
}

#[cfg(test)]
mod tests;
