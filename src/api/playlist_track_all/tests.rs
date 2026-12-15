use super::window;
use crate::test_http::serve;
use crate::{ApiResponse, NcmError, PlaylistSnapshot, Query};
use serde_json::json;

fn detail() -> ApiResponse {
    ApiResponse {
        status: 200,
        body: json!({"code":"200", "playlist":{"trackIds":[{"id":"12"},{"id":24},{"id":12}]}}),
        cookie: vec![],
    }
}

#[test]
fn snapshot_preserves_duplicates_and_rejects_incomplete_ids() {
    let mut response = detail();
    let snapshot = PlaylistSnapshot::from_detail(&response).unwrap();
    assert_eq!(
        serde_json::to_value(&*snapshot.0).unwrap(),
        json!([{"id":12},{"id":24},{"id":12}])
    );
    assert_eq!(window(&snapshot.0, 2, usize::MAX)[0].id, 12);
    response.body["playlist"]["trackIds"][1] = json!({});
    assert!(matches!(
        PlaylistSnapshot::from_detail(&response),
        Err(NcmError::Api { code: 502, .. })
    ));
    response.body["playlist"] = json!({"tracks": [{"id":12}]});
    assert!(PlaylistSnapshot::from_detail(&response).is_err());
}

#[compio::test]
async fn two_pages_share_one_detail_and_stop_at_snapshot_end() {
    let (api, server) = serve(vec![
        (
            "200 OK",
            "",
            r#"{"code":200,"playlist":{"trackIds":[{"id":1},{"id":2},{"id":3}]}}"#,
        ),
        ("200 OK", "", r#"{"code":200,"songs":[{"id":1},{"id":2}]}"#),
        ("200 OK", "", r#"{"code":200,"songs":[{"id":3}]}"#),
    ]);
    let query = Query::new().param("id", "10");
    let snapshot =
        PlaylistSnapshot::from_detail(&api.playlist_detail(&query).await.unwrap()).unwrap();
    for (offset, first) in [(0, 1), (2, 3)] {
        let page = api
            .playlist_tracks_page(&snapshot, offset, 2, &query)
            .await
            .unwrap();
        assert_eq!(page.body["songs"][0]["id"], first);
    }
    for offset in [3, 4, usize::MAX] {
        let page = api
            .playlist_tracks_page(&snapshot, offset, usize::MAX, &query)
            .await
            .unwrap();
        assert_eq!(page.body["songs"], json!([]));
    }
    assert!(matches!(
        api.playlist_tracks_page(&snapshot, 0, 0, &query).await,
        Err(NcmError::InvalidParam(_))
    ));
    let requests = server.join().unwrap();
    assert!(requests[0].starts_with("POST /eapi/v6/playlist/detail "));
    for request in &requests[1..] {
        assert!(request.starts_with("POST /eapi/v3/song/detail "));
    }
}

#[compio::test]
async fn standalone_guards_invalid_ranges_shrinking_and_empty_playlists() {
    let (api, server) = serve(vec![
        (
            "200 OK",
            "",
            r#"{"code":200,"playlist":{"trackIds":[{"id":9}]}}"#,
        ),
        ("200 OK", "", r#"{"code":200,"playlist":{"trackIds":[]}}"#),
        ("200 OK", "", r#"{"code":502,"message":"unavailable"}"#),
    ]);
    for name in ["offset", "limit"] {
        for bad in ["-1", "18446744073709551616", "invalid"] {
            assert!(matches!(
                api.playlist_track_all(&Query::new().param(name, bad)).await,
                Err(NcmError::InvalidParam(_))
            ));
        }
    }
    for offset in ["100", "0"] {
        let page = api
            .playlist_track_all(&Query::new().param("offset", offset))
            .await
            .unwrap();
        assert_eq!(page.body["songs"], json!([]));
    }
    let failed = api.playlist_track_all(&Query::new()).await.unwrap();
    assert_eq!(failed.status, 502);
    assert_eq!(failed.body["message"], "unavailable");
    assert!(
        server
            .join()
            .unwrap()
            .iter()
            .all(|req| req.starts_with("POST /eapi/v6/playlist/detail "))
    );
}
