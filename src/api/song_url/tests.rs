use crate::Query;
use crate::test_http::serve;
use serde_json::json;

#[compio::test]
async fn batch_orders_stably_without_synthesizing_or_dropping_rows() {
    let (api, server) = serve(vec![
        (
            "200 OK",
            "Set-Cookie: batch=1; Path=/\r\n",
            r#"{"code":"200","extra":9,"data":[
                {"id":88},{"id":2,"url":"first"},{"id":"x"},{"id":"7"},
                {"id":"2","url":"second"},{"id":7},{"id":18446744073709551615},{"missing":true}
            ]}"#,
        ),
        ("200 OK", "", r#"{"code":502,"message":"busy"}"#),
    ]);
    let query = Query::new().param("id", " 7,2,,7,18446744073709551615,3 ");
    let response = api.song_url(&query).await.unwrap();
    assert_eq!(response.cookie, ["batch=1; Path=/"]);
    assert_eq!(
        response.body,
        json!({"code":"200","extra":9,"data":[
            {"id":"7"},{"id":7},{"id":2,"url":"first"},{"id":"2","url":"second"},
            {"id":u64::MAX},{"id":88},{"id":"x"},{"missing":true}
        ]})
    );
    let failed = api.song_url(&query).await.unwrap();
    assert_eq!(failed.body, json!({"code":502,"message":"busy"}));
    let requests = server.join().unwrap();
    assert!(requests[0].starts_with("POST /eapi/song/enhance/player/url "));
}
