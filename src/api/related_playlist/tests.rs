use crate::Query;
use crate::test_http::serve_with;

#[compio::test]
async fn related_playlists_decode_charset_bom_and_utf8_fallback() {
    let html = r#"<div class="cver u-cover u-cover-3"><img src="cover"><a class="sname f-fs1 s-fc0" href="/playlist?id=7">中文歌单</a><a class="nm nm f-thide s-fc3" href="/user/home?id=8">作者</a>"#;
    let (gbk, _, _) = encoding_rs::GBK.encode(html);
    let utf16: Vec<u8> = std::iter::once(0xfeff)
        .chain(html.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    let (api, server) = serve_with(
        vec![
            (
                "200 OK",
                "Content-Type: text/html; charset=\"gbk\"\r\n",
                gbk.into_owned(),
            ),
            (
                "200 OK",
                "Content-Type: text/html; charset=utf-8\r\n",
                utf16,
            ),
            (
                "200 OK",
                "Content-Type: text/html; charset=unrecognized\r\n",
                html.as_bytes().to_vec(),
            ),
            ("200 OK", "", html.as_bytes().to_vec()),
        ],
        |_| {},
    );
    for _ in 0..4 {
        let response = api
            .related_playlist(&Query::new().param("id", "123"))
            .await
            .unwrap();
        let playlist = &response.body["playlists"][0];
        assert_eq!(playlist["name"], "中文歌单");
        assert_eq!(playlist["creator"]["nickname"], "作者");
    }
    server.join().unwrap();
}
