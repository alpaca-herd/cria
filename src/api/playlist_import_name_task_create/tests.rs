use super::import_data;
use crate::test_http::serve;
use crate::{NcmError, Query};
use chrono::NaiveDateTime;
use serde_json::{Value, json};

fn unpack(field: &Value) -> Value {
    serde_json::from_str(field.as_str().unwrap()).unwrap()
}

#[test]
fn local_wins_and_only_translates_provided_metadata() {
    let query = Query::new()
        .param(
            "local",
            r#"[{"name":"歌","artist":"甲","album":"乙","id":7},{"name":"B"}]"#,
        )
        .param("text", "ignored")
        .param("link", "invalid")
        .param("playlistName", "ignored")
        .param("importStarPlaylist", "1");
    let data = import_data(&query).unwrap();
    assert_eq!(data["importStarPlaylist"], true);
    assert!(data.get("songs").is_none());
    assert!(data.get("playlistName").is_none());
    assert_eq!(
        unpack(&data["multiSongs"]),
        json!([{"songName":"歌","artistName":"甲","albumName":"乙"},{"songName":"B"}])
    );
}

#[test]
fn link_overrides_text_and_encodes_each_uri_without_escaping_delimiters() {
    let query = Query::new()
        .param(
            "link",
            r#"["https://example.org/歌 单?q=1&v=a+b#top","https://example.org/%20"]"#,
        )
        .param("text", "ignored")
        .param("playlistName", "清单")
        .param("importStarPlaylist", "0");
    let data = import_data(&query).unwrap();
    assert_eq!(data["importStarPlaylist"], false);
    assert_eq!(data["playlistName"], "清单");
    assert_eq!(data["taskIdForLog"], "");
    assert_eq!(
        unpack(&data["songs"]),
        json!([
            {"name":"清单","type":"","url":"https://example.org/%E6%AD%8C%20%E5%8D%95?q=1&v=a+b#top"},
            {"name":"清单","type":"","url":"https://example.org/%2520"}
        ])
    );
}

#[test]
fn validate_ipv6_before_encoding_the_original_link() {
    let q = Query::new().param(
        "link",
        r#"["https://[::1]/playlist","https://[2001:db8::1]:8443/歌 单"]"#,
    );
    let songs = unpack(&import_data(&q).unwrap()["songs"]);
    assert_eq!(songs[0]["url"], "https://%5B::1%5D/playlist");
    assert_eq!(
        songs[1]["url"],
        "https://%5B2001:db8::1%5D:8443/%E6%AD%8C%20%E5%8D%95"
    );
}

#[test]
fn text_uses_one_local_timestamp_and_encode_uri_rules() {
    let query = Query::new().param("text", "歌\nA & B!~*'();,/?:@=+$#[]");
    let data = import_data(&query).unwrap();
    let name = data["playlistName"].as_str().unwrap();
    NaiveDateTime::parse_from_str(name, "导入音乐 %Y/%m/%d %H:%M:%S").unwrap();
    assert_eq!(data["importStarPlaylist"], false);
    assert_eq!(
        unpack(&data["songs"]),
        json!([{"name":name,"type":"","url":"rpc://playlist/import?text=%E6%AD%8C%0AA%20&%20B!~*'();,/?:@=+$#%5B%5D"}])
    );
}

#[compio::test]
async fn invalid_imports_do_not_send_even_one_request() {
    let (api, server) = serve(vec![("200 OK", "", r#"{"code":200,"taskId":17}"#)]);
    for (key, value) in [
        ("playlistName", "no source"),
        ("text", " \n"),
        ("local", "["),
        ("local", "[]"),
        ("local", "[null]"),
        ("local", r#"[{"name":"ok"},{}]"#),
        ("local", r#"[{"name":" "}]"#),
        ("local", r#"[{"name":"song","artist":false}]"#),
        ("local", r#"[{"name":"song","album":null}]"#),
        ("link", "{}"),
        ("link", "["),
        ("link", "[]"),
        ("link", "[3]"),
        ("link", r#"["https://example.org", " "]"#),
        ("link", r#"["not a link"]"#),
        (
            "link",
            r#"["https://example.org/valid", "https://:443/playlist"]"#,
        ),
        ("link", r#"["https:/playlist?next=https://example.org"]"#),
        ("link", r#"["https:///playlist"]"#),
        ("link", r#"["https://user@/playlist"]"#),
        ("link", r#"["https://[::1/playlist"]"#),
        ("link", r#"["https://example.org:abc/playlist"]"#),
        ("link", r#"["https://bad host/playlist"]"#),
    ] {
        let query = Query::new().param(key, value);
        let result = api.playlist_import_name_task_create(&query).await;
        assert!(
            matches!(result, Err(NcmError::InvalidParam(_))),
            "{key}: {value}"
        );
    }
    let query = Query::new().param("text", "valid");
    let result = api.playlist_import_name_task_create(&query).await.unwrap();
    assert_eq!(result.body["taskId"], 17);
    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].starts_with("POST /eapi/playlist/import/name/task/create "));
}
