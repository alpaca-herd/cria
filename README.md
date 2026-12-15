<h1 align="center">CRIA</h1>

<p align="center">
	<a href="README.md">English</a>
	&nbsp;&nbsp;&nbsp;|&nbsp;&nbsp;&nbsp;
	<a href="README_zh.md">简体中文</a>
</p>

<p align="center" style="color:gray;">
	Cloud-music Rust Integration API — a native Rust client for the NetEase Cloud Music API.
</p>

<p align="center">
    <img src="https://img.shields.io/badge/Language-Rust-orange?logo=rust&logoColor=white" alt="Rust">
    <img src="https://img.shields.io/badge/Runtime-compio-informational" alt="compio">
    <img src="https://img.shields.io/badge/License-MIT-blue?logo=opensourceinitiative&logoColor=white" alt="License">
    <a href="https://crates.io/crates/cria-api"><img src="https://img.shields.io/crates/v/cria-api?logo=rust" alt="crates.io"></a>
    <a href="https://docs.rs/cria-api"><img src="https://img.shields.io/docsrs/cria-api?logo=docs.rs" alt="docs.rs"></a>
    <a href="https://github.com/alpaca-herd/cria/actions/workflows/ci.yml"><img src="https://github.com/alpaca-herd/cria/actions/workflows/ci.yml/badge.svg?branch=develop" alt="CI"></a>
</p>

## Overview

CRIA is a native Rust client maintained independently by the CNMPlayer project. It originated from
[ncm-api-rs](https://github.com/imsyy/ncm-api-rs), a Rust port of NeteaseCloudMusicApi Enhanced.
[MFC-Creations/NeteaseCloudMusicApi](https://github.com/MFC-Creations/NeteaseCloudMusicApi) is now the primary reference for endpoint behavior, not a build or runtime dependency.
Applications call CRIA directly without starting a Node.js service:

- over 450 endpoint methods on `ApiClient`; most take a `Query`, while uploads also accept file bytes;
- the weapi / eapi / linuxapi / xeapi encryption schemes and plain api requests, including the xeapi
  key registration and session handshake;
- a client-owned session: cookies from `Set-Cookie` are merged automatically, the device ID is
  caller-persisted, and every request sets its own User-Agent and Referer;
- runs on the [compio](https://github.com/compio-rs/compio) runtime and sends requests through an injected
  [`cyper::Client`](https://github.com/compio-rs/cyper), so proxies and connection reuse stay under the caller's control.

CRIA was developed as the networking layer of [CNMPlayer](https://github.com/professor-lee/CNMPlayer) and
split out of that repository with its history preserved. CNMPlayer is its first consumer.
Not all endpoints have been verified against the live service.

> CRIA is unofficial and not affiliated with NetEase Cloud Music. Read [DISCLAIMER.md](DISCLAIMER.md) before use.

## Installation

The crate is published on crates.io as **`cria-api`** and imported as **`cria`**:

```toml
[dependencies]
cria-api = "0.1"
cyper = "0.9"
compio = { version = "0.19", features = ["macros"] }
```

To try unreleased changes, depend on the repository instead and pin a revision:
`cria-api = { git = "https://github.com/alpaca-herd/cria", rev = "<commit>" }`.

Building requires Rust 1.95 or newer (the compio stack uses `std::cfg_select!`) and, with the default
`native-tls` feature, the system OpenSSL development package (`libssl-dev` on Debian/Ubuntu, `openssl` on Arch).

## Quick start

```rust
use cria::{ApiClient, NcmError, Query};

#[compio::main]
async fn main() -> Result<(), NcmError> {
    let http = cyper::Client::builder().build()?;
    let api = ApiClient::new(None, http);

    let query = Query::new().param("keywords", "海阔天空").param("limit", "5");
    let response = api.cloudsearch(&query).await?;
    println!("{}", response.body["result"]["songCount"]);
    Ok(())
}
```

A complete version lives in [`examples/cloudsearch.rs`](examples/cloudsearch.rs):
`cargo run --example cloudsearch -- 海阔天空`.

Endpoints return `Result<ApiResponse, NcmError>`. Read the JSON `body` and response `cookie` values as
described in the [Rust endpoint reference](docs/API.md) (Simplified Chinese). `Ok` and the compatibility
`status` of 200 do **not** imply business success. `business_code()` reads a numeric or string `body.code`;
use `require_success()` only for steps requiring an explicit 200, not for QR polling (800–803).

For multiple pages, call `playlist_detail` once, construct `PlaylistSnapshot::from_detail(&response)`, then
call `playlist_tracks_page(&snapshot, offset, limit, &query)`. Refresh by creating a new snapshot. For one
page, use `playlist_track_all`. `cloud`, `cloud_upload_token`, `cloud_upload_complete` and
`playlist_cover_update_with_image` complement the individual upload steps. These additions require a
revision containing the changes listed under **Unreleased** in [CHANGELOG.md](CHANGELOG.md).

## Client contract

- **Runtime.** `ApiClient` wraps `cyper::Client`, which is `!Send`; use it on the compio runtime thread
  that created it. Clones are cheap and share the session.
- **Network configuration.** Proxies, DNS and connection pooling are configured on the injected
  `cyper::Client`; `Query` and request options do not carry proxy settings. CRIA explicitly sets User-Agent
  and Referer; the injected client may supply other default headers.
- **Session.** Requests that do not set a cookie through `Query` use the client session and merge the
  response `Set-Cookie` back into it (`Max-Age<=0` or an expired `Expires` deletes the cookie).
  `set_cookie` / `clear_cookie` replace or clear the session; requests issued before the change do not write
  stale cookies back. Read `cookie()` to persist the session and `cookie_value("MUSIC_U")` to test for a login.
  A cookie passed through `Query` applies to that request only.
- **Device identity.** `ApiClient::new` generates a random device ID. Persist `device_id()` and restore it
  with `set_device_id` before cloning. Registration keys are cached per device, including requests with
  private cookies. Negotiated sessions are not shared with private-cookie requests. Changing the shared
  login during a compound operation stops subsequent steps. Requests already sent cannot be undone.
- **Timeouts.** Each HTTP exchange, including a direct call or upload part, has its own connection-to-body
  deadline (`ApiClient::DEFAULT_TIMEOUT`, 30 s, adjustable with `set_timeout`). Expiry returns `NcmError::Timeout`.
  Key registration has a separate deadline, including time waiting for a concurrent registration.
  The optional token preflight is capped at 10 s and is best effort.

## Cargo features

| Feature | Default | Effect |
| --- | --- | --- |
| `native-tls` | yes | HTTPS through the platform TLS stack (`cyper/native-tls`). |
| `gzip` | yes | Accept and decode gzip-compressed API responses. |
| `brotli` | yes | Accept and decode brotli-compressed API responses. |

With `--no-default-features` the crate still compiles, but it cannot reach HTTPS endpoints unless another
crate in the build enables a TLS backend on `cyper`.

## Project status

- Latest release: `0.1.1`, published on [crates.io](https://crates.io/crates/cria-api); API documentation on [docs.rs](https://docs.rs/cria-api).
- Releases are tagged on GitHub and published to crates.io by CI; see [CHANGELOG.md](CHANGELOG.md) and the
  [GitHub Releases](https://github.com/alpaca-herd/cria/releases).
- See [CONTRIBUTING.md](CONTRIBUTING.md) for intentional differences and excluded modules.
- Integration tests use local TCP servers and never contact the live service.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for the branch rules, development commands, CI and how to port an
endpoint, and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) for community expectations.

## Acknowledgements

CRIA builds on the work of the NeteaseCloudMusicApi projects and the earlier Rust port `ncm-api-rs`.
[ACKNOWLEDGEMENTS.md](ACKNOWLEDGEMENTS.md) lists them together with their license notices.

## License

[MIT](LICENSE). Content and services accessed through the library are not covered by this license; see
[DISCLAIMER.md](DISCLAIMER.md).
