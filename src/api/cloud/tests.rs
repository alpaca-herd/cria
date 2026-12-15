use super::CloudFile;
use crate::api::Query;
use crate::error::NcmError;
use crate::test_http::serve;
use serde_json::json;

const CHECK: &str = r#"{"code":200,"needUpload":true,"songId":21}"#;
const RESOURCE: &str = r#"{"code":200,"result":{"resourceId":"for-info"}}"#;
const GRANT: &str =
    r#"{"code":200,"result":{"objectKey":"folder/file 1","token":"transfer","resourceId":18}}"#;
const LBS: &str = r#"{"upload":["https://nosup-hz1.127.net/","https://unused.invalid"]}"#;
const INFO: &str = r#"{"code":"200","songId":42}"#;
const PUBLISH: &str = r#"{"code":200,"published":true}"#;
const FAILURE: &str = r#"{"code":"502","msg":"never-print-this"}"#;

fn routes(requests: &[String]) -> Vec<&str> {
    requests
        .iter()
        .map(|head| head.split_once(" HTTP/").unwrap().0)
        .collect()
}

fn query() -> Query {
    Query::new()
        .param("filename", "a song.mp3")
        .param("md5", "900150983cd24fb0d6963f7d28e17f72")
        .param("fileSize", "3")
}

#[test]
fn audio_metadata_keeps_original_filename_but_sanitizes_only_the_stem() {
    let file = CloudFile::new(" A. B\tC.FLAC", "hash").unwrap();
    assert_eq!(file.name, "A_BC");
    assert_eq!(file.ext, "flac");
    assert_eq!(file.filename, " A. B\tC.FLAC");
    assert_eq!(CloudFile::new("无后缀", "hash").unwrap().ext, "mp3");
}

#[compio::test]
async fn existing_bytes_still_need_a_resource_and_publication_but_no_nos_upload() {
    let (client, server) = serve(vec![
        (
            "200 OK",
            "Set-Cookie: check=yes\r\n",
            r#"{"code":"200","needUpload":false,"songId":"21"}"#,
        ),
        ("200 OK", "", RESOURCE),
        ("200 OK", "", INFO),
        ("200 OK", "", PUBLISH),
    ]);
    let response = client
        .cloud(&Query::new(), "sample.mp3", vec![1], None)
        .await
        .unwrap();
    assert_eq!(response.body["songId"], "21");
    assert_eq!(response.body["needUpload"], false);
    assert_eq!(response.body["published"], true);
    assert_eq!(response.cookie, ["check=yes"]);
    assert_eq!(
        routes(&server.join().unwrap()),
        [
            "POST /eapi/cloud/upload/check",
            "POST /eapi/nos/token/alloc",
            "POST /eapi/upload/cloud/info/v2",
            "POST /eapi/cloud/pub/v2"
        ]
    );
}

#[compio::test]
async fn new_bytes_use_the_bucket_grant_and_actual_digest_before_publication() {
    let (client, server) = serve(vec![
        ("200 OK", "", CHECK),
        ("200 OK", "", RESOURCE),
        ("200 OK", "", GRANT),
        ("200 OK", "", LBS),
        ("200 OK", "", r#"{"offset":3}"#),
        ("200 OK", "", INFO),
        ("200 OK", "", PUBLISH),
    ]);
    let result = client
        .cloud(
            &Query::new().param("md5", "ignore").param("fileSize", "99"),
            "sample.FLAC",
            b"abc".to_vec(),
            Some("audio/flac"),
        )
        .await
        .unwrap();
    assert_eq!(result.body["published"], true);
    let calls = server.join().unwrap();
    assert_eq!(
        routes(&calls),
        [
            "POST /eapi/cloud/upload/check",
            "POST /eapi/nos/token/alloc",
            "POST /weapi/nos/token/alloc",
            "GET /lbs?version=1.0&bucketname=jd-musicrep-privatecloud-audio-public",
            "POST /jd-musicrep-privatecloud-audio-public/folder%2Ffile%201?offset=0&complete=true&version=1.0",
            "POST /eapi/upload/cloud/info/v2",
            "POST /eapi/cloud/pub/v2"
        ]
    );
    let upload = calls[4].to_ascii_lowercase();
    assert!(upload.contains("content-md5: 900150983cd24fb0d6963f7d28e17f72\r\n"));
    assert!(upload.contains("content-type: audio/flac\r\n"));
    assert!(upload.contains("content-length: 3\r\n"));
    for (i, head) in calls.iter().enumerate() {
        assert_eq!(
            head.to_ascii_lowercase().contains("x-nos-token: transfer"),
            i == 4
        );
    }
}

#[compio::test]
async fn direct_upload_token_describes_the_external_transfer_without_sending_bytes() {
    let (client, server) = serve(vec![
        ("200 OK", "", CHECK),
        ("200 OK", "", GRANT),
        ("200 OK", "", LBS),
    ]);
    let result = client.cloud_upload_token(&query()).await.unwrap();
    assert_eq!(
        result.body["data"],
        json!({
            "needUpload": true, "songId": 21, "uploadToken": "transfer", "resourceId": 18,
            "objectKey": "folder/file 1", "bucket": "jd-musicrep-privatecloud-audio-public",
            "md5": "900150983cd24fb0d6963f7d28e17f72", "fileSize": 3, "filename": "a song.mp3",
            "uploadUrl": "https://nosup-hz1.127.net/jd-musicrep-privatecloud-audio-public/folder%2Ffile%201?offset=0&complete=true&version=1.0"
        })
    );
    assert_eq!(
        routes(&server.join().unwrap()),
        [
            "POST /eapi/cloud/upload/check",
            "POST /weapi/nos/token/alloc",
            "GET /lbs?version=1.0&bucketname=jd-musicrep-privatecloud-audio-public"
        ]
    );
}

#[compio::test]
async fn direct_completion_returns_the_new_id_and_stops_when_info_does_not_supply_one() {
    let query = query().param("songId", "21").param("resourceId", "18");
    let (client, server) = serve(vec![
        ("200 OK", "Set-Cookie: info=ok\r\n", INFO),
        ("200 OK", "", PUBLISH),
    ]);
    let result = client.cloud_upload_complete(&query).await.unwrap();
    assert_eq!(result.body["data"]["songId"], 42);
    assert_eq!(result.body["data"]["published"], true);
    assert_eq!(result.cookie, ["info=ok"]);
    assert_eq!(
        routes(&server.join().unwrap()),
        ["POST /eapi/upload/cloud/info/v2", "POST /eapi/cloud/pub/v2"]
    );

    let (client, server) = serve(vec![("200 OK", "", r#"{"code":200}"#)]);
    let error = client.cloud_upload_complete(&query).await.unwrap_err();
    assert!(error.to_string().contains("songId"));
    assert_eq!(
        routes(&server.join().unwrap()),
        ["POST /eapi/upload/cloud/info/v2"]
    );
}

#[compio::test]
async fn normalized_business_failures_stop_each_cloud_write_and_do_not_echo_credentials() {
    let steps = [CHECK, RESOURCE, GRANT, LBS, "{}", INFO, PUBLISH];
    for index in [0, 1, 2, 5, 6] {
        let mut script: Vec<_> = steps[..index].iter().map(|&s| ("200 OK", "", s)).collect();
        script.push(("200 OK", "", FAILURE));
        let (client, server) = serve(script);
        let error = client
            .cloud(&Query::new(), "file.mp3", vec![1], None)
            .await
            .unwrap_err();
        assert!(matches!(error, NcmError::Api { code: 502, .. }));
        assert!(!error.to_string().contains("never-print-this"));
        assert_eq!(server.join().unwrap().len(), index + 1);
    }
}

#[compio::test]
async fn missing_grants_or_incomplete_transport_cannot_publish() {
    for (steps, field) in [
        (vec![r#"{"code":200,"songId":1}"#], "needUpload"),
        (vec![CHECK, r#"{"code":200,"result":{}}"#], "resourceId"),
        (
            vec![
                CHECK,
                RESOURCE,
                r#"{"code":200,"result":{"objectKey":"x"}}"#,
            ],
            "token",
        ),
        (vec![CHECK, RESOURCE, GRANT, r#"{"upload":[]}"#], "LBS"),
        (vec![CHECK, RESOURCE, GRANT, LBS, FAILURE], "NOS"),
        (
            vec![CHECK, RESOURCE, GRANT, LBS, r#"{"offset":0}"#],
            "offset",
        ),
    ] {
        let script = steps.iter().map(|&s| ("200 OK", "", s)).collect();
        let (client, server) = serve(script);
        let error = client
            .cloud(&Query::new(), "file.mp3", vec![1], None)
            .await
            .unwrap_err();
        assert!(error.to_string().contains(field));
        assert_eq!(server.join().unwrap().len(), steps.len());
    }
}

#[compio::test]
async fn cloud_import_checks_only_when_needed_and_honors_refusal() {
    let query = query().param("song", "title").param("bitrate", "320000");
    let (client, server) = serve(vec![
        (
            "200 OK",
            "",
            r#"{"code":200,"data":[{"upload":0,"songId":22}]}"#,
        ),
        ("200 OK", "", PUBLISH),
        ("200 OK", "", PUBLISH),
        (
            "200 OK",
            "",
            r#"{"code":200,"data":[{"upload":2,"songId":23}]}"#,
        ),
    ]);
    client.cloud_import(&query).await.unwrap();
    client
        .cloud_import(&Query::new().param("song", "title").param("songId", "22"))
        .await
        .unwrap();
    assert!(matches!(
        client.cloud_import(&query).await,
        Err(NcmError::Unknown(_))
    ));
    assert_eq!(
        routes(&server.join().unwrap()),
        [
            "POST /eapi/cloud/upload/check/v2",
            "POST /eapi/cloud/user/song/import",
            "POST /eapi/cloud/user/song/import",
            "POST /eapi/cloud/upload/check/v2"
        ]
    );
}

#[compio::test]
async fn replacing_login_between_steps_stops_gateway_and_direct_writes() {
    use crate::test_http::serve_with;
    use std::sync::mpsc;
    let import = r#"{"code":200,"data":[{"upload":0,"songId":22}]}"#;
    let picture = r#"{"code":200,"result":{"objectKey":"cover.jpg","token":"local","docId":91}}"#;
    for (index, replies) in [
        vec![import],
        vec![INFO],
        vec![CHECK],
        vec![CHECK, RESOURCE, GRANT, LBS],
        vec![picture],
        vec![picture, "{}"],
        vec![picture, "{}"],
        vec![CHECK, GRANT],
        vec![import],
    ]
    .into_iter()
    .enumerate()
    {
        let pause = replies.len() - 1;
        let mut script: Vec<_> = replies
            .into_iter()
            .map(|body| ("200 OK", "", body))
            .collect();
        let private = index == 8;
        if private {
            script.push(("200 OK", "", PUBLISH));
        }
        script.push(("200 OK", "", PUBLISH));
        let (ready, received) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let (client, server) = serve_with(script, move |n| {
            if n == pause {
                ready.send(()).unwrap();
                gate.recv_timeout(std::time::Duration::from_secs(3))
                    .unwrap();
            }
        });
        client.set_cookie("MUSIC_U=before");
        let sibling = client.clone();
        let changed = compio::runtime::spawn(async move {
            compio::runtime::spawn_blocking(move || received.recv().unwrap())
                .await
                .unwrap();
            sibling.clear_cookie();
            sibling.set_cookie("MUSIC_U=after");
            release.send(()).unwrap();
        });
        let q = query()
            .param("song", "test")
            .param("bitrate", "320000")
            .param("id", "23");
        let result = match index {
            0 => client.cloud_import(&q).await,
            1 => {
                client
                    .cloud_upload_complete(&q.param("resourceId", "1").param("songId", "2"))
                    .await
            }
            2 | 3 => client.cloud(&q, "x.mp3", vec![1, 2, 3], None).await,
            4 => client.avatar_upload(&q, vec![1]).await,
            5 => {
                client
                    .playlist_cover_update_with_image(&q, "p.jpg", vec![1], None)
                    .await
            }
            6 => {
                client
                    .voice_upload_with_cover(
                        &q.param("voiceListId", "1")
                            .param("categoryId", "2")
                            .param("secondCategoryId", "3")
                            .param("description", "ok"),
                        "v.mp3",
                        vec![2],
                        None,
                        "p.jpg",
                        vec![1],
                        None,
                    )
                    .await
            }
            7 => client.cloud_upload_token(&q).await,
            _ => client.cloud_import(&q.cookie("MUSIC_U=private")).await,
        };
        changed.await.unwrap();
        if private {
            assert_eq!(result.unwrap().body["published"], true);
        } else {
            assert!(
                matches!(result, Err(NcmError::Unknown(ref msg)) if msg.contains("登录状态已变化")),
                "case {index}: {result:?}"
            );
        }
        client
            .cloud_publish(&Query::new().param("songId", "99"))
            .await
            .unwrap();
        let calls = server.join().unwrap();
        assert!(
            calls
                .last()
                .unwrap()
                .starts_with("POST /eapi/cloud/pub/v2 ")
        );
        if private {
            for head in &calls[..2] {
                assert!(head.contains("MUSIC_U=private"));
                assert!(!head.contains("MUSIC_U=after") && !head.contains("MUSIC_U=before"));
            }
        }
        assert!(calls.last().unwrap().contains("MUSIC_U=after"));
        assert_eq!(client.cookie_value("MUSIC_U").as_deref(), Some("after"));
    }
}
