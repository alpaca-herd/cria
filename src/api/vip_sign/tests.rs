use crate::Query;
use crate::test_http::serve;

#[compio::test]
async fn both_sign_in_stages_must_report_business_success() {
    for (second, expected) in [(r#"{"code":"200"}"#, true), (r#"{"code":"502"}"#, false)] {
        let (api, server) = serve(vec![
            ("200 OK", "", r#"{"code":"200"}"#),
            ("200 OK", "", second),
        ]);
        let response = api.vip_sign(&Query::new()).await.unwrap();
        assert_eq!(response.body["signed"], expected);
        assert_eq!(response.body["taskSign"]["code"], "200");
        assert_eq!(
            response.body["checkinDetail"]["code"],
            if expected { "200" } else { "502" }
        );
        server.join().unwrap();
    }
}
