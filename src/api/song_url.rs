use super::Query;
use crate::error::Result;
use crate::request::{ApiClient, ApiResponse, CryptoType};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fmt::Write;

impl ApiClient {
    /// 歌曲播放链接
    /// 对应 Node.js module/song_url.js（/song/url）
    pub async fn song_url(&self, query: &Query) -> Result<ApiResponse> {
        let ids: Vec<_> = query
            .get("id")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        let data = json!({
            "ids": serde_json::to_string(&ids)?,
            "br": query.get_i64("br", 999000)
        });
        let mut response = self
            .request(
                "/api/song/enhance/player/url",
                data,
                query.to_option(CryptoType::default()),
            )
            .await?;
        if ids.len() > 1
            && let Some(rows) = response.body.get_mut("data").and_then(Value::as_array_mut)
            && rows.len() > 1
        {
            order_by_id(&ids, rows);
        }
        Ok(response)
    }
}

fn order_by_id(ids: &[&str], rows: &mut [Value]) {
    // 与上游 indexOf 一样，重复 ID 取首次出现的位置。未请求的条目稳定放在末尾。
    let mut positions = HashMap::with_capacity(ids.len());
    for (index, &id) in ids.iter().enumerate() {
        positions.entry(id).or_insert(index);
    }
    let mut number = String::new();
    let mut ranks = Vec::with_capacity(rows.len());
    for row in rows.iter() {
        let id = match row.get("id") {
            Some(Value::String(id)) => Some(id.as_str()),
            Some(Value::Number(id)) if id.is_i64() || id.is_u64() => {
                number.clear();
                write!(number, "{id}").unwrap();
                Some(number.as_str())
            }
            _ => None,
        };
        ranks.push(
            id.and_then(|id| positions.get(id))
                .copied()
                .unwrap_or(ids.len()),
        );
    }
    if ranks.is_sorted() {
        return;
    }

    // 稳定计数排序：先求每个桶的末端，再倒序分配目标位置，原地交换而不复制回包。
    let mut ends = vec![0; ids.len() + 1];
    for &rank in &ranks {
        ends[rank] += 1;
    }
    for i in 1..ends.len() {
        ends[i] += ends[i - 1];
    }
    for rank in ranks.iter_mut().rev() {
        ends[*rank] -= 1;
        *rank = ends[*rank];
    }
    for i in 0..rows.len() {
        while ranks[i] != i {
            let target = ranks[i];
            rows.swap(i, target);
            ranks.swap(i, target);
        }
    }
}

#[cfg(test)]
mod tests;
