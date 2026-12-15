use super::{Voice, append_part, multipart_id, voice_metadata};
use crate::api::Query;
use crate::error::NcmError;
use crate::test_http::serve;
use crate::upload::NosObject;
use bytes::Bytes;
use http::header::{ETAG, HeaderMap, HeaderValue};
use serde_json::json;

const GRANT: &str =
    r#"{"code":200,"result":{"objectKey":"folder/track.flac","docId":55,"token":"voice-only"}}"#;
const INIT: &str = "<InitiateMultipartUploadResult xmlns='urn:nos'><UploadId>a+b/=</UploadId></InitiateMultipartUploadResult>";
const COMPLETE: &str =
    "<CompleteMultipartUploadResult><ETag>ok</ETag></CompleteMultipartUploadResult>";
const SUCCESS: &str = r#"{"code":"200"}"#;
const FAILURE: &str = r#"{"code":502,"msg":"never-print-this"}"#;

fn query() -> Query {
    Query::new()
        .param("voiceListId", "1")
        .param("categoryId", "2")
        .param("secondCategoryId", "3")
        .param("description", "test")
        .param("coverImgId", "original")
}

#[test]
fn metadata_preserves_dotted_titles_and_explicit_cover_ids() {
    let query = query().param("composedSongs", "10,20");
    let voice = Voice::new(&query, " one. two.FLAC", vec![1], None).unwrap();
    let data = voice_metadata(&query, &voice.name, &json!(55), &json!(87));
    assert_eq!(data[0]["name"], "one_two");
    assert_eq!(data[0]["coverImgId"], 87);
    assert_eq!(data[0]["dfsId"], 55);
    assert_eq!(data[0]["composedSongs"], json!(["10", "20"]));
    let custom = query.param("songName", "episode 1.2");
    let voice = Voice::new(&custom, "name", vec![1], None).unwrap();
    assert_eq!(voice.name, "episode 1.2");
    assert_eq!(voice.ext, "mp3");
}

#[test]
fn multipart_ids_must_belong_to_a_successful_initialization() {
    for invalid in [
        "<Error><UploadId>other</UploadId></Error>",
        "<InitiateMultipartUploadResult><UploadId>  </UploadId></InitiateMultipartUploadResult>",
        "<InitiateMultipartUploadResult><UploadId>broken",
        "<InitiateMultipartUploadResult><UploadId>a</UploadId><UploadId>b</UploadId></InitiateMultipartUploadResult>",
    ] {
        assert!(matches!(
            multipart_id(invalid.as_bytes()),
            Err(NcmError::Unknown(_))
        ));
    }
    assert_eq!(multipart_id(INIT.as_bytes()).unwrap(), "a%2Bb%2F%3D");
    assert_eq!(
        multipart_id(format!("\u{feff}{INIT}").as_bytes()).unwrap(),
        "a%2Bb%2F%3D"
    );
}

#[test]
fn completion_preserves_part_numbers_and_escapes_each_etag() {
    let mut xml = String::new();
    let mut headers = HeaderMap::new();
    headers.insert(ETAG, HeaderValue::from_static("\"a&b<c>\""));
    append_part(&mut xml, 1, &headers).unwrap();
    headers.insert(ETAG, HeaderValue::from_static("second"));
    append_part(&mut xml, 2, &headers).unwrap();
    assert_eq!(
        xml,
        concat!(
            "<Part><PartNumber>1</PartNumber><ETag>\"a&amp;b&lt;c&gt;\"</ETag></Part>",
            "<Part><PartNumber>2</PartNumber><ETag>second</ETag></Part>"
        )
    );
    headers.insert(ETAG, HeaderValue::from_static("\"\""));
    assert!(matches!(
        append_part(&mut xml, 3, &headers),
        Err(NcmError::Unknown(_))
    ));
}

#[compio::test]
async fn missing_middle_etag_stops_before_later_parts_and_completion() {
    let (client, server) = serve(vec![
        ("200 OK", "", INIT),
        ("200 OK", "ETag: first\r\n", ""),
        ("200 OK", "", ""),
    ]);
    let grant = json!({ "objectKey": "track", "token": "voice-only" });
    let error = client
        .upload_voice_parts(
            &NosObject::parse(&grant).unwrap(),
            HeaderValue::from_static("audio/mpeg"),
            Bytes::from_static(b"abcde"),
            2,
        )
        .await
        .unwrap_err();
    assert!(error.to_string().contains("ETag"));
    let calls = server.join().unwrap();
    assert!(calls[1].starts_with("PUT /track?partNumber=1&uploadId=a%2Bb%2F%3D "));
    assert!(calls[2].starts_with("PUT /track?partNumber=2&uploadId=a%2Bb%2F%3D "));
}

#[compio::test]
async fn cover_then_voice_keeps_grants_separate_and_scopes_gateway_headers() {
    let (client, server) = serve(vec![
        (
            "200 OK",
            "",
            r#"{"code":200,"result":{"objectKey":"pic.jpg","token":"image-only","docId":87}}"#,
        ),
        ("200 OK", "", SUCCESS),
        ("200 OK", "", GRANT),
        ("200 OK", "", INIT),
        ("200 OK", "ETag: block-1\r\n", ""),
        (
            "200 OK",
            "",
            "\u{feff}<?xml version=\"1.0\"?><CompleteMultipartUploadResult><ETag>ok</ETag></CompleteMultipartUploadResult>",
        ),
        ("200 OK", "", SUCCESS),
        ("200 OK", "", r#"{"code":200,"data":{"voiceId":100}}"#),
        ("200 OK", "", SUCCESS),
    ]);
    let result = client
        .voice_upload_with_cover(
            &query(),
            "episode.flac",
            vec![1, 2],
            Some("audio/flac"),
            "picture.jpg",
            vec![3],
            None,
        )
        .await
        .unwrap();
    assert_eq!(result.body["data"]["voiceId"], 100);
    client
        .cloud_publish(&Query::new().param("songId", "5"))
        .await
        .unwrap();
    let calls = server.join().unwrap();
    let paths: Vec<_> = calls
        .iter()
        .map(|head| head.split_once(" HTTP/").unwrap().0)
        .collect();
    assert_eq!(
        paths,
        [
            "POST /weapi/nos/token/alloc",
            "POST /yyimgs/pic.jpg?offset=0&complete=true&version=1.0",
            "POST /weapi/nos/token/alloc",
            "POST /folder%2Ftrack.flac?uploads",
            "PUT /folder%2Ftrack.flac?partNumber=1&uploadId=a%2Bb%2F%3D",
            "POST /folder%2Ftrack.flac?uploadId=a%2Bb%2F%3D",
            "POST /eapi/voice/workbench/voice/batch/upload/preCheck",
            "POST /eapi/voice/workbench/voice/batch/upload/v2",
            "POST /eapi/cloud/pub/v2"
        ]
    );
    for (i, call) in calls.iter().enumerate() {
        let head = call.to_ascii_lowercase();
        assert_eq!(head.contains("x-nos-token: image-only"), i == 1);
        assert_eq!(
            head.contains("x-nos-token: voice-only"),
            (3..=7).contains(&i)
        );
    }
    assert!(
        calls[3]
            .to_ascii_lowercase()
            .contains("x-nos-meta-content-type: audio/flac")
    );
    assert!(
        calls[4]
            .to_ascii_lowercase()
            .contains("content-type: audio/flac")
    );
}

#[compio::test]
async fn multipart_http_and_embedded_xml_errors_do_not_reach_precheck() {
    for (status, body) in [
        ("403 Forbidden", "never-print-this"),
        (
            "200 OK",
            "\u{feff}<Error><Message>never-print-this</Message></Error>",
        ),
        ("200 OK", "\u{feff}"),
        ("200 OK", "\u{feff} \r\n"),
        ("200 OK", r#"{"offset":0}"#),
        (
            "200 OK",
            "<Error><Message>never-print-this</Message></Error>",
        ),
        (
            "200 OK",
            "<CompleteMultipartUploadResult><Error/></CompleteMultipartUploadResult>",
        ),
    ] {
        let (client, server) = serve(vec![
            ("200 OK", "", GRANT),
            ("200 OK", "", INIT),
            ("200 OK", "ETag: a\r\n", ""),
            (status, "", body),
        ]);
        let error = client
            .voice_upload(&query(), "a.mp3", vec![1], None)
            .await
            .unwrap_err();
        assert!(matches!(
            error,
            NcmError::Api { code: 403, .. } | NcmError::Unknown(_)
        ));
        assert!(!error.to_string().contains("never-print-this"));
        assert_eq!(server.join().unwrap().len(), 4);
    }
}

#[compio::test]
async fn voice_requires_explicit_success_for_all_api_stages() {
    for (index, failure) in [(0, FAILURE), (4, "{}"), (4, FAILURE), (5, FAILURE)] {
        let mut script = vec![
            ("200 OK", "", GRANT),
            ("200 OK", "", INIT),
            ("200 OK", "ETag: a\r\n", ""),
            ("200 OK", "", COMPLETE),
            ("200 OK", "", SUCCESS),
        ];
        script.truncate(index);
        script.push(("200 OK", "", failure));
        let (client, server) = serve(script);
        let error = client
            .voice_upload(&query(), "a.mp3", vec![1], None)
            .await
            .unwrap_err();
        assert!(matches!(error, NcmError::Api { code: 502, .. }));
        assert!(!error.to_string().contains("never-print-this"));
        assert_eq!(server.join().unwrap().len(), index + 1);
    }
}
