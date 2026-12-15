use crate::test_http::serve;
use crate::{NcmError, Query};

#[compio::test]
async fn response_identity_change_stops_fallback_but_a_renewal_can_continue() {
    let missing = r#"{"code":200,"data":{"url":null}}"#;
    let found = r#"{"code":200,"data":[{"url":"https://media.invalid/test"}]}"#;
    let (client, server) = serve(vec![
        ("200 OK", "Set-Cookie: MUSIC_U=second; Path=/\r\n", missing),
        ("200 OK", "Set-Cookie: MUSIC_U=second; Path=/\r\n", missing),
        ("200 OK", "", found),
    ]);
    client.set_cookie("MUSIC_U=first");
    let query = Query::new().param("id", "1");
    assert!(
        matches!(client.song_url_v1_302(&query).await,Err(NcmError::Unknown(msg)) if msg.contains("登录状态已变化"))
    );
    let result = client.song_url_v1_302(&query).await.unwrap();
    assert_eq!(result.body["redirectUrl"], "https://media.invalid/test");
    let calls = server.join().unwrap();
    assert!(calls[0].contains("MUSIC_U=first"));
    assert!(calls[1].starts_with("POST /eapi/song/enhance/download/url/v1 "));
    assert!(calls[2].starts_with("POST /eapi/song/enhance/player/url/v1 "));
    assert!(
        calls[1..]
            .iter()
            .all(|call| call.contains("MUSIC_U=second"))
    );
}
