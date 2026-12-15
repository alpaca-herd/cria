<p align="center">
	<a href="CHANGELOG.md">English</a>
	&nbsp;&nbsp;&nbsp;|&nbsp;&nbsp;&nbsp;
	<a href="CHANGELOG_zh.md">简体中文</a>
</p>

# Changelog

All notable changes to the `cria-api` crate are recorded here, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html); before 1.0, a minor version bump may break the
public API. `CHANGELOG_zh.md` carries the same entries in Simplified Chinese.

## [Unreleased]

## [0.1.2] - 2026-12-15

**Upgrading from 0.1.1:** Pass the required action explicitly for writes. For `like` and `asc`, use `true`, `false`, `1` or `0` instead of an empty string. Check the business code rather than relying on the compatibility `status` alone.

### Added

- Read numeric and string business codes with `ApiResponse::business_code()` and `business_code_in()`. Use `require_success()` for steps that require explicit success.
- `PlaylistSnapshot` and `playlist_tracks_page` let callers page through one ordered set of playlist IDs.
- Cloud upload, upload URL lookup, completion and publication, checked cloud import and playlist cover updates from image bytes now complement individual upload steps.

### Changed

- CRIA remains independently maintained and now uses [MFC-Creations/NeteaseCloudMusicApi](https://github.com/MFC-Creations/NeteaseCloudMusicApi) as its primary reference for endpoint behavior.
- `like` on `like` and `asc` on `dj_program` accept only `true` / `1` and `false` / `0`. Missing required actions and invalid playlist imports return `InvalidParam` before sending requests.
- Clients share device registration keys, not login sessions, with private-cookie requests. Each caller has its own registration deadline. Switching accounts stops subsequent steps in shared-session operations. Direct HTTP calls and upload parts respect the per-request timeout.
- Uploads check reported byte counts and accept UTF-8 BOMs in multipart XML. Related playlists respect the response charset. Playlist import validates absolute links before encoding, including IPv6 hosts. Music availability uses the same code parser for nested results.

### Fixed

- Out-of-range playlist offsets no longer panic. Activity aggregation preserves account failures. Likes on activity comments use the full `threadId`.
- `check_music` adds availability information without discarding the original data. `song_url` follows the input ID order. Playlist import supplies default names and encodes URIs.
- Uploads stop after failed steps and preserve file names containing multiple dots.
- `ad_get` selects the first ad in JavaScript property order rather than lexicographic key order. JSON objects now preserve insertion order.

## [0.1.1] - 2026-11-19

### Changed

- The documentation states the provenance accurately: CRIA is maintained by CNMPlayer, originates from
  ncm-api-rs and keeps its endpoints in sync with api-enhanced.
- Releases are cut from GitHub: a `vX.Y.Z` tag on `main` publishes the crate to crates.io through CI and
  creates the matching GitHub Release.
- Synced ten endpoint behavior changes with api-enhanced, including xeapi/check-token routes, the new voice-list search path, VIP sign-in's two-step response, vivid URL fallback handling, and client-side NMTID propagation.
- For `voicelist_search`, pass `keyword` instead of `podcastName` and set `offset` explicitly if starting at 0. The new defaults are `limit=10` and `offset=30`.
- For `vip_sign`, read `body.signed` to determine whether sign-in succeeded. The raw sign-in and check-in detail responses are now under `body.taskSign` and `body.checkinDetail`.

### Added

- Added 82 api-enhanced endpoint ports. Eight upstream modules remain intentionally omitted as documented in CONTRIBUTING.md.

### Fixed

- `user_event_all` reports failed pages instead of returning a successful but incomplete result.

## [0.1.0] - 2026-11-17

First release as a standalone crate, split out of CNMPlayer with its history preserved.

### Added

- `ApiClient` with about 370 endpoint methods, one file per upstream api-enhanced module, parameters passed
  through `Query`; responses are returned as `ApiResponse` with the raw JSON body.
- weapi, eapi, linuxapi and xeapi encryption and plain api requests, including the xeapi key registration
  and session handshake.
- A client-owned session: `Set-Cookie` values are merged into the session automatically, the device ID can
  be persisted and restored, and every request sets its own User-Agent and Referer.
- A single per-request deadline (`ApiClient::DEFAULT_TIMEOUT`, adjustable with `set_timeout`).
- Cargo features `native-tls`, `gzip` and `brotli`, enabled by default.

[Unreleased]: https://github.com/alpaca-herd/cria/compare/v0.1.2...HEAD
[0.1.2]: https://github.com/alpaca-herd/cria/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/alpaca-herd/cria/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/alpaca-herd/cria/releases/tag/v0.1.0
