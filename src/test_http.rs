//! 离线 HTTP 脚本；客户端只替换目的地，仍使用真实的请求编码和传输。
use crate::ApiClient;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub(crate) fn route(mut request: cyper::Request, origin: Option<&str>) -> cyper::Request {
    if let Some(origin) = origin {
        let url = request.url();
        let mut target = format!("{origin}{}", url.path());
        if let Some(query) = url.query() {
            target.push('?');
            target.push_str(query);
        }
        *request.url_mut() = target.parse().unwrap();
    }
    request
}

pub(crate) fn serve(
    responses: Vec<(&'static str, &'static str, &'static str)>,
) -> (ApiClient, JoinHandle<Vec<String>>) {
    serve_with(responses, |_| {})
}

pub(crate) fn serve_with<B: AsRef<[u8]> + Send + 'static>(
    responses: Vec<(&'static str, &'static str, B)>,
    mut before_reply: impl FnMut(usize) + Send + 'static,
) -> (ApiClient, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut api = ApiClient::new(None, cyper::Client::builder().no_proxy().build().unwrap());
    api.test_origin = Some(format!("http://{}", listener.local_addr().unwrap()));
    api.set_timeout(Duration::from_secs(5));
    listener.set_nonblocking(true).unwrap();
    let server = thread::spawn(move || {
        let mut requests = Vec::with_capacity(responses.len());
        for (status, extra, body) in responses {
            let deadline = Instant::now() + Duration::from_secs(5);
            let mut stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(
                            Instant::now() < deadline,
                            "missing request {}",
                            requests.len() + 1
                        );
                        thread::sleep(Duration::from_millis(1));
                    }
                    Err(e) => panic!("accept: {e}"),
                }
            };
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut head = String::new();
            let mut length = 0;
            loop {
                let start = head.len();
                assert_ne!(reader.read_line(&mut head).unwrap(), 0);
                let line = &head[start..];
                if line == "\r\n" {
                    break;
                }
                if let Some((k, v)) = line.split_once(':')
                    && k.eq_ignore_ascii_case("content-length")
                {
                    length = v.trim().parse().unwrap();
                }
            }
            std::io::copy(&mut reader.take(length), &mut std::io::sink()).unwrap();
            let body = body.as_ref();
            before_reply(requests.len());
            requests.push(head);
            write!(
                stream,
                "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .unwrap();
            stream.write_all(&body).unwrap();
        }
        requests
    });
    (api, server)
}
