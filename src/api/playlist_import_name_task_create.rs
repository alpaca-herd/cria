use super::Query;
use crate::error::{NcmError, Result};
use crate::request::{ApiClient, ApiResponse, CryptoType};
use chrono::Local;
use serde::Serialize;
use serde_json::{Map, Value, json};
use url::Url;

impl ApiClient {
    /// 歌单导入 - 元数据/文字/链接导入
    /// 对应 Node.js module/playlist_import_name_task_create.js（/playlist/import/name/task/create）
    pub async fn playlist_import_name_task_create(&self, query: &Query) -> Result<ApiResponse> {
        self.request(
            "/api/playlist/import/name/task/create",
            import_data(query)?,
            query.to_option(CryptoType::default()),
        )
        .await
    }
}

fn import_data(query: &Query) -> Result<Value> {
    let starred = query.get_bool("importStarPlaylist", false);
    // 上游优先使用 local；非元数据导入时，link 会覆盖 text。
    if let Some(local) = query.get("local").filter(|s| !s.is_empty()) {
        let mut songs: Vec<Map<String, Value>> = serde_json::from_str(local)
            .map_err(|_| NcmError::InvalidParam("local 必须是歌曲对象数组".into()))?;
        if songs.is_empty() {
            return Err(NcmError::InvalidParam("local 不能为空数组".into()));
        }
        for song in &mut songs {
            let name = song.remove("name");
            let artist = song.remove("artist");
            let album = song.remove("album");
            song.clear();
            let name = name
                .filter(|name| name.as_str().is_some_and(|s| !s.trim().is_empty()))
                .ok_or_else(|| NcmError::InvalidParam("local.name 必须是非空字符串".into()))?;
            song.insert("songName".into(), name);
            for (key, value) in [("artistName", artist), ("albumName", album)] {
                if let Some(value) = value {
                    if !value.is_string() {
                        return Err(NcmError::InvalidParam(
                            "local.artist 和 album 必须是字符串".into(),
                        ));
                    }
                    song.insert(key.into(), value);
                }
            }
        }
        return Ok(json!({
            "importStarPlaylist": starred,
            "multiSongs": serde_json::to_string(&songs)?
        }));
    }

    let default_name;
    let name = match query.get("playlistName").filter(|s| !s.trim().is_empty()) {
        Some(name) => name,
        None => {
            // 固定本地日期格式，避免依赖运行环境的区域设置。
            default_name = Local::now()
                .format("导入音乐 %Y/%-m/%-d %H:%M:%S")
                .to_string();
            &default_name
        }
    };
    let entry = |url| ImportEntry {
        name,
        kind: "",
        url,
    };
    let songs = if let Some(link) = query.get("link").filter(|s| !s.is_empty()) {
        let links: Vec<String> = serde_json::from_str(link)
            .map_err(|_| NcmError::InvalidParam("link 必须是链接字符串数组".into()))?;
        if links.is_empty() {
            return Err(NcmError::InvalidParam("link 不能为空数组".into()));
        }
        let mut entries = Vec::with_capacity(links.len());
        for link in links {
            // 在原始 URI 上验证 authority；不能用经 encodeURI 转义过的 IPv6 方括号判断主机。
            // URL 解析器会宽松修复 https:///path 等链接，所以还需显式要求非空 authority。
            let authority = link
                .split_once(':')
                .and_then(|(_, rest)| rest.strip_prefix("//"))
                .and_then(|rest| rest.split(['/', '?', '#']).next());
            if authority.is_none_or(|host| host.is_empty() || host.contains(['\\', ' ']))
                || link.trim() != link
                || link.chars().any(char::is_control)
                || !Url::parse(&link)
                    .is_ok_and(|uri| uri.host_str().is_some_and(|host| !host.is_empty()))
            {
                return Err(NcmError::InvalidParam("link 中必须是有效的链接".into()));
            }
            entries.push(entry(encode_uri(&link)));
        }
        serde_json::to_string(&entries)?
    } else {
        let text = query
            .get("text")
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| NcmError::InvalidParam("请提供 local、link 或非空 text".into()))?;
        let url = format!("rpc://playlist/import?text={}", encode_uri(text));
        serde_json::to_string(&[entry(url)])?
    };
    Ok(json!({
        "importStarPlaylist": starred,
        "playlistName": name,
        "taskIdForLog": "",
        "songs": songs
    }))
}

#[derive(Serialize)]
struct ImportEntry<'a> {
    name: &'a str,
    #[serde(rename = "type")]
    kind: &'static str,
    url: String,
}

// JS encodeURI 保留 URI 分隔符，与编码单个查询参数的 encodeURIComponent 不同。
fn encode_uri(input: &str) -> String {
    const HEX: &[u8] = b"0123456789ABCDEF";
    let mut output = String::with_capacity(input.len());
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'();,/?:@&=+$#".contains(&byte) {
            output.push(char::from(byte));
        } else {
            output.push('%');
            output.push(char::from(HEX[(byte >> 4) as usize]));
            output.push(char::from(HEX[(byte & 15) as usize]));
        }
    }
    output
}

#[cfg(test)]
mod tests;
