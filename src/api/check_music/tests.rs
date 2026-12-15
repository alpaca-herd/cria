use crate::Query;
use crate::test_http::serve;
use serde_json::json;

#[compio::test]
async fn availability_keeps_song_details_business_errors_and_cookies() {
    let (api, server) = serve(vec![
        (
            "200 OK",
            "Set-Cookie: play=1; Path=/\r\n",
            r#"{"code":"200","data":[{"code":"200","id":7}],"trace":42}"#,
        ),
        (
            "200 OK",
            "",
            r#"{"code":200,"data":[{"code":404},{"code":200}]}"#,
        ),
        (
            "200 OK",
            "",
            r#"{"code":502,"data":[{"code":200}],"message":"busy"}"#,
        ),
        ("200 OK", "", r#"{"code":200,"data":[]}"#),
        (
            "200 OK",
            "",
            r#"{"code":" 200 ","data":[{"code":" 200 "}]}"#,
        ),
    ]);
    let query = Query::new().param("id", "7");
    let available = api.check_music(&query).await.unwrap();
    assert_eq!(available.cookie, ["play=1; Path=/"]);
    assert_eq!(
        available.body,
        json!({"code":"200","data":[{"code":"200","id":7}],"trace":42,"success":true,"message":"ok"})
    );
    let unavailable = api.check_music(&query).await.unwrap();
    assert_eq!(unavailable.body["success"], false);
    assert_eq!(unavailable.body["message"], "亲爱的,暂无版权");
    let error = api.check_music(&query).await.unwrap();
    assert_eq!(error.body["code"], 502);
    assert_eq!(error.body["message"], "busy");
    assert_eq!(error.body["success"], false);
    let empty = api.check_music(&query).await.unwrap();
    assert_eq!(empty.body["success"], false);
    assert_eq!(empty.body["data"], json!([]));
    let padded = api.check_music(&query).await.unwrap();
    assert_eq!(padded.body["success"], true);
    assert_eq!(padded.body["data"][0]["code"], " 200 ");
    let requests = server.join().unwrap();
    assert!(requests[0].starts_with("POST /weapi/song/enhance/player/url "));
}
