<p align="center">
	<a href="CHANGELOG.md">English</a>
	&nbsp;&nbsp;&nbsp;|&nbsp;&nbsp;&nbsp;
	<a href="CHANGELOG_zh.md">简体中文</a>
</p>

# 更新记录

本文件按从新到旧记录 `cria-api` crate 的重要变更。格式遵循 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，版本号遵循[语义化版本](https://semver.org/lang/zh-CN/spec/v2.0.0.html)；1.0 之前，次版本号升级可能包含公开 API 的破坏性变更。`CHANGELOG.md` 以英文记录相同条目。

## [Unreleased]

## [0.1.2] - 2026-12-15

**从 0.1.1 升级：** 写操作须显式提供操作参数。`like` 与 `asc` 请传 `true`、`false`、`1` 或 `0`，不要传空字符串。需要判断成功时请检查业务码，不要只看兼容状态 `status`。

### 新增

- `ApiResponse::business_code()` 与 `business_code_in()` 读取数字或字符串业务码；`require_success()` 用于要求明确成功的步骤。
- `PlaylistSnapshot` 和 `playlist_tracks_page` 可按一次歌单详情的 ID 顺序连续翻页。
- 在保留分步接口的同时提供云盘上传、上传地址查询、完成发布、自动检查后导入及按图片更新歌单封面的复合调用。

### 变更

- CRIA 继续独立维护，当前接口语义主要参考 [MFC-Creations/NeteaseCloudMusicApi](https://github.com/MFC-Creations/NeteaseCloudMusicApi)。
- `like` 的 `like`、`dj_program` 的 `asc` 仅接受 `true` / `1` 和 `false` / `0`。缺少必需操作参数、非法歌单导入输入会在请求前返回 `InvalidParam`。
- 临时 Cookie 请求可复用同设备注册公钥，但不共享登录会话。每个调用者有独立的注册期限；更换账号会中止共享登录态下复合操作的后续步骤。直连与上传分块也使用单次请求超时设置。
- 上传校验服务端明确返回的字节数，分块 XML 支持 UTF-8 BOM。相关歌单遵循网页编码。歌单导入在编码前检查绝对链接并支持 IPv6 主机。歌曲可用性内外层统一解析业务码。

### 修复

- 歌单越界取页不再崩溃；动态账号查询失败不再误报未登录；动态评论点赞使用完整 `threadId`。
- `check_music` 保留原数据并补充可用性说明；`song_url` 按请求 ID 排序；歌单导入补齐默认名称与 URI 编码。
- 上传步骤失败时停止后续提交；修正多点文件名处理。
- `ad_get` 按 JavaScript 属性顺序选择首个广告，不再按键名字典序选择。JSON 对象保留插入顺序。

## [0.1.1] - 2026-11-19

### 变更

- 文档准确说明来源链：CRIA 由 CNMPlayer 维护，源自 ncm-api-rs，并持续对照 api-enhanced 同步接口。
- 发版以 GitHub 为准：在 `main` 上推送 `vX.Y.Z` tag 后，由 CI 将 crate 发布到 crates.io 并创建对应的 GitHub Release。
- 同步 api-enhanced 的十项接口行为变更，包含 xeapi/易盾 token 路径、新声音列表搜索地址、黑胶乐签两步回包、vivid 音质回退以及客户端 NMTID 传递。
- `voicelist_search` 改用 `keyword`，不再读取 `podcastName`；从第 0 条开始查询时需显式传 `offset=0`。新默认值为 `limit=10`、`offset=30`。
- `vip_sign` 的签到结果请读 `body.signed`；原始签到和打卡详情回包分别位于 `body.taskSign` 和 `body.checkinDetail`。

### 新增

- 新增 82 个 api-enhanced 接口移植；另有 8 个上游模块按 CONTRIBUTING.md 所述有意不移植。

### 修复

- `user_event_all` 不再把分页失败当成成功，避免将不完整的动态列表当作完整结果返回。

## [0.1.0] - 2026-11-17

首个独立 crate 版本，从 CNMPlayer 拆出并保留提交历史。

### 新增

- `ApiClient` 提供约 370 个接口方法，与上游 api-enhanced 模块一一对应、一模块一文件，参数通过 `Query` 传入；回包以带原始 JSON body 的 `ApiResponse` 返回。
- weapi、eapi、linuxapi、xeapi 加密与明文 api 请求，含 xeapi 密钥注册与会话握手。
- 会话归客户端所有：自动合并 `Set-Cookie`，设备 ID 可持久化与恢复，每个请求自行设置 User-Agent 与 Referer。
- 单一请求 deadline（`ApiClient::DEFAULT_TIMEOUT`，可用 `set_timeout` 调整）。
- Cargo feature `native-tls`、`gzip`、`brotli`，默认启用。

[Unreleased]: https://github.com/alpaca-herd/cria/compare/v0.1.2...HEAD
[0.1.2]: https://github.com/alpaca-herd/cria/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/alpaca-herd/cria/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/alpaca-herd/cria/releases/tag/v0.1.0
