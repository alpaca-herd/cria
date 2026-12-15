use crate::Query;
use crate::test_http::serve;
use serde_json::{Value, json};

#[compio::test]
async fn account_failure_is_not_replaced_with_missing_login() {
    for (body, expected) in [
        (r#"{"code":502,"message":"account unavailable"}"#, 502),
        (r#"{"code":"502","message":"account unavailable"}"#, 502),
        (r#"{"code":400,"message":"invalid request"}"#, 400),
    ] {
        let (api, server) = serve(vec![("200 OK", "Set-Cookie: error=1; Path=/\r\n", body)]);
        let result = api.user_event_all(&Query::new()).await.unwrap();
        assert_eq!(result.status, expected);
        assert_eq!(result.body, serde_json::from_str::<Value>(body).unwrap());
        assert_eq!(result.cookie, ["error=1; Path=/"]);
        assert!(server.join().unwrap()[0].starts_with("POST /weapi/nuser/account/get "));
    }
    let (api, server) = serve(vec![("200 OK", "", "{}")]);
    let missing = api.user_event_all(&Query::new()).await.unwrap();
    assert_eq!(missing.status, 401);
    server.join().unwrap();
}

#[compio::test]
async fn missing_account_code_does_not_discard_a_valid_uid() {
    let (api, server) = serve(vec![
        ("200 OK", "", r#"{"profile":{"userId":42}}"#),
        (
            "200 OK",
            "",
            r#"{"code":"200","events":[{"id":1}],"more":false}"#,
        ),
    ]);
    let response = api.user_event_all(&Query::new()).await.unwrap();
    assert_eq!(response.body["events"], json!([{"id":1}]));
    assert!(server.join().unwrap()[1].starts_with("POST /eapi/event/get/42 "));
}

#[compio::test]
async fn later_page_error_is_not_reported_as_success() {
    let failure = r#"{"code":502,"message":"page unavailable"}"#;
    let (api, server) = serve(vec![
        (
            "200 OK",
            "Set-Cookie: account=1; Path=/\r\n",
            r#"{"code":200,"account":{"id":42}}"#,
        ),
        (
            "200 OK",
            "Set-Cookie: first=1; Path=/\r\n",
            r#"{"code":200,"more":true,"lasttime":123,"events":[{"id":1}]}"#,
        ),
        ("200 OK", "Set-Cookie: failed=1; Path=/\r\n", failure),
    ]);
    let response = api.user_event_all(&Query::new()).await.unwrap();
    let requests = server.join().unwrap();
    assert!(requests[0].starts_with("POST /weapi/nuser/account/get "));
    for request in &requests[1..] {
        assert!(request.starts_with("POST /eapi/event/get/42 "));
    }
    assert_eq!(response.status, 502);
    assert_eq!(
        response.body,
        serde_json::from_str::<Value>(failure).unwrap()
    );
    assert_eq!(
        response.cookie,
        ["account=1; Path=/", "first=1; Path=/", "failed=1; Path=/"]
    );
}
