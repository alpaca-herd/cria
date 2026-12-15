use super::Query;
use crate::error::{NcmError, Result};
use crate::request::ApiResponse;
use crate::test_http::serve;

#[track_caller]
fn assert_invalid(result: Result<ApiResponse>) {
    assert!(matches!(result, Err(NcmError::InvalidParam(_))));
}

#[compio::test]
async fn invalid_actions_never_reach_http_or_token_preflight() {
    // 两个响应仅供末尾的有效操作使用；提前发送任何请求都会改变记录或耗尽响应。
    let (client, server) = serve(vec![("200 OK", "", r#"{"code":200}"#); 2]);
    let base = Query::new()
        .param("id", "42")
        .param("mvid", "42")
        .param("rid", "42")
        .param("pid", "42")
        .param("tracks", "12,34")
        .param("cid", "7")
        .param("commentId", "7")
        .param("content", "hello")
        .param("type", "0");
    for value in [
        None,
        Some(""),
        Some(" 1"),
        Some("true"),
        Some("-1"),
        Some("2"),
    ] {
        let mut query = base.clone();
        if let Some(t) = value {
            query = query.param("t", t).param("op", t);
        }
        assert_invalid(client.album_sub(&query).await);
        assert_invalid(client.artist_sub(&query).await);
        assert_invalid(client.dj_sub(&query).await);
        assert_invalid(client.mv_sub(&query).await);
        assert_invalid(client.video_sub(&query).await);
        assert_invalid(client.follow(&query).await);
        assert_invalid(client.broadcast_sub(&query).await);
        assert_invalid(client.comment_like(&query).await);
        assert_invalid(client.resource_like(&query).await);
        assert_invalid(client.playlist_tracks(&query).await);
        if value != Some("2") {
            assert_invalid(client.playlist_subscribe(&query).await);
            assert_invalid(client.comment(&query).await);
        }
    }
    for value in ["", "yes", "TRUE", " 0", "1 ", "2"] {
        let query = base.clone().param("like", value).param("asc", value);
        assert_invalid(client.like(&query).await);
        assert_invalid(client.dj_program(&query).await);
    }
    let event = base.clone().param("t", "1").param("type", "6");
    for query in [
        event.clone(),
        event.clone().param("threadId", ""),
        event.param("threadId", "  "),
        base.clone().param("t", "1").param("type", "99"),
    ] {
        assert_invalid(client.comment(&query).await);
        assert_invalid(client.resource_like(&query).await);
        assert_invalid(client.comment_like(&query).await);
    }

    client
        .artist_sub(&base.clone().param("t", "1"))
        .await
        .unwrap();
    client.album_sub(&base.param("t", "0")).await.unwrap();
    let requests = server.join().unwrap();
    assert!(requests[0].starts_with("POST /weapi/artist/sub "));
    assert!(requests[1].starts_with("POST /weapi/album/unsub "));
}

#[test]
fn public_bool_reader_still_falls_back_for_unrecognized_values() {
    let query = Query::new().param("like", "unknown");
    for default in [true, false] {
        assert_eq!(query.get_bool("like", default), default);
        assert_eq!(query.get_bool("missing", default), default);
    }
}

#[test]
fn standalone_comment_endpoints_build_event_threads_from_resource_ids() {
    let query = Query::new()
        .param("type", "6")
        .param("id", "42")
        .param("threadId", "A_EV_2_987");
    assert_eq!(query.required_comment_thread().unwrap(), "A_EV_2_42");
    assert_eq!(query.resource_thread("33").unwrap(), "A_EV_2_33");
    for invalid in [
        Query::new().param("id", "42"),
        Query::new().param("type", "6"),
        query.clone().param("type", "9"),
        query.param("id", ""),
    ] {
        assert!(matches!(
            invalid.required_comment_thread(),
            Err(NcmError::InvalidParam(_))
        ));
    }
}
