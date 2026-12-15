use crate::api::Query;
use crate::error::NcmError;
use crate::test_http::serve;

const PICTURE: &str =
    r#"{"code":200,"result":{"objectKey":"covers/file.jpg","docId":"91","token":"picture-only"}}"#;

#[compio::test]
async fn avatar_and_playlist_return_their_respective_shapes_and_keep_tokens_local() {
    let (client, server) = serve(vec![
        ("200 OK", "", PICTURE),
        ("200 OK", "", r#"{"code":200,"size":"2"}"#),
        ("200 OK", "", r#"{"code":200,"avatar":"updated"}"#),
        ("200 OK", "", PICTURE),
        ("200 OK", "", ""),
        ("200 OK", "", r#"{"code":200,"cover":"updated"}"#),
        ("200 OK", "", r#"{"code":200}"#),
    ]);
    let avatar = client
        .avatar_upload(&Query::new(), vec![1, 2])
        .await
        .unwrap();
    assert_eq!(avatar.body["avatar"], "updated");
    assert_eq!(avatar.body["imgId"], "91");
    let query = Query::new().param("id", "100");
    let cover = client
        .playlist_cover_update_with_image(&query, "cover.png", vec![3], Some("image/png"))
        .await
        .unwrap();
    assert_eq!(cover.body["data"]["imgId"], "91");
    assert_eq!(cover.body["data"]["cover"], "updated");
    assert_eq!(
        cover.body["data"]["url_pre"],
        "https://p1.music.126.net/covers/file.jpg"
    );
    client
        .playlist_cover_update(&query.param("coverImgId", "10"))
        .await
        .unwrap();
    let calls = server.join().unwrap();
    assert!(calls[0].starts_with("POST /weapi/nos/token/alloc "));
    assert!(
        calls[1].starts_with("POST /yyimgs/covers/file.jpg?offset=0&complete=true&version=1.0 ")
    );
    assert!(
        calls[1]
            .to_ascii_lowercase()
            .contains("content-type: image/jpeg")
    );
    assert!(calls[2].starts_with("POST /eapi/user/avatar/upload/v1 "));
    assert!(
        calls[4]
            .to_ascii_lowercase()
            .contains("content-type: image/png")
    );
    for call in &calls[5..] {
        assert!(call.starts_with("POST /weapi/playlist/cover/update "));
    }
    for (i, call) in calls.iter().enumerate() {
        assert_eq!(
            call.to_ascii_lowercase()
                .contains("x-nos-token: picture-only"),
            matches!(i, 1 | 4)
        );
    }
}

#[compio::test]
async fn picture_must_have_a_doc_id_and_successful_http_and_business_receipts() {
    let (client, server) = serve(vec![
        (
            "200 OK",
            "",
            r#"{"code":200,"result":{"objectKey":"key","token":"private"}}"#,
        ),
        ("200 OK", "", PICTURE),
        ("403 Forbidden", "", "private"),
        ("200 OK", "", PICTURE),
        ("200 OK", "", r#"{"code":502,"msg":"private"}"#),
        ("200 OK", "", PICTURE),
        ("200 OK", "", "{}"),
        ("200 OK", "", r#"{"code":"502","msg":"private"}"#),
    ]);
    let query = Query::new();
    let missing = client.avatar_upload(&query, vec![1]).await.unwrap_err();
    assert!(missing.to_string().contains("docId"));
    let http = client.avatar_upload(&query, vec![1]).await.unwrap_err();
    assert!(matches!(http, NcmError::Api { code: 403, .. }));
    let nos = client.avatar_upload(&query, vec![1]).await.unwrap_err();
    assert!(matches!(nos, NcmError::Unknown(_)));
    let business = client.avatar_upload(&query, vec![1]).await.unwrap_err();
    assert!(matches!(business, NcmError::Api { code: 502, .. }));
    for error in [missing, http, nos, business] {
        assert!(!error.to_string().contains("private"));
    }
    let calls = server.join().unwrap();
    assert_eq!(
        calls
            .iter()
            .filter(|head| head.contains("/avatar/upload/"))
            .count(),
        1
    );
}

#[test]
fn all_explicit_nos_lengths_must_match_the_sent_bytes() {
    for body in [r#"{"size":3,"offset":"3"}"#, r#"{"code":200}"#, ""] {
        super::check_nos_body(body.as_bytes(), 3).unwrap();
    }
    for body in [
        r#"{"size":3,"offset":"1"}"#,
        r#"{"offset":3,"size":"0"}"#,
        r#"{"size":null}"#,
        r#"{"offset":-1}"#,
        r#"{"size":"bad"}"#,
        r#"{"size":4}"#,
    ] {
        assert!(matches!(
            super::check_nos_body(body.as_bytes(), 3),
            Err(NcmError::Unknown(_))
        ));
    }
}

#[compio::test]
async fn incomplete_picture_is_not_applied() {
    let (client, server) = serve(vec![
        ("200 OK", "", PICTURE),
        ("200 OK", "", r#"{"code":200,"size":"0"}"#),
    ]);
    let err = client
        .avatar_upload(&Query::new(), vec![1, 2])
        .await
        .unwrap_err();
    assert!(err.to_string().contains("size"));
    assert_eq!(server.join().unwrap().len(), 2);
}
