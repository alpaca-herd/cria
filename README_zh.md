<h1 align="center">CRIA</h1>

<p align="center">
	<a href="README.md">English</a>
	&nbsp;&nbsp;&nbsp;|&nbsp;&nbsp;&nbsp;
	<a href="README_zh.md">简体中文</a>
</p>

<p align="center" style="color:gray;">
	Cloud-music Rust Integration API —— 网易云音乐 API 的 Rust 原生客户端。
</p>

<p align="center">
    <img src="https://img.shields.io/badge/Language-Rust-orange?logo=rust&logoColor=white" alt="Rust">
    <img src="https://img.shields.io/badge/Runtime-compio-informational" alt="compio">
    <img src="https://img.shields.io/badge/License-MIT-blue?logo=opensourceinitiative&logoColor=white" alt="License">
    <a href="https://crates.io/crates/cria-api"><img src="https://img.shields.io/crates/v/cria-api?logo=rust" alt="crates.io"></a>
    <a href="https://docs.rs/cria-api"><img src="https://img.shields.io/docsrs/cria-api?logo=docs.rs" alt="docs.rs"></a>
    <a href="https://github.com/alpaca-herd/cria/actions/workflows/ci.yml"><img src="https://github.com/alpaca-herd/cria/actions/workflows/ci.yml/badge.svg?branch=develop" alt="CI"></a>
</p>

## 项目简介

CRIA 是 CNMPlayer 项目独立维护的原生 Rust 客户端，源自 [ncm-api-rs](https://github.com/imsyy/ncm-api-rs)
（NeteaseCloudMusicApi Enhanced 的 Rust 移植）。后续接口语义主要参考 [MFC-Creations/NeteaseCloudMusicApi](https://github.com/MFC-Creations/NeteaseCloudMusicApi)，
不将其作为构建或运行时依赖。应用可直接调用 CRIA，无须启动 Node.js 服务：

- `ApiClient` 提供 450 多个接口方法，多数通过 `Query` 传参，上传方法还可接收文件字节；
- 支持 weapi / eapi / linuxapi / xeapi 加密与明文 api 请求，包括 xeapi 的公钥注册与会话握手；
- 会话归客户端所有：自动合并响应的 `Set-Cookie`，设备 ID 由调用方持久化，每个请求自己设置 User-Agent 与 Referer；
- 运行在 [compio](https://github.com/compio-rs/compio) 运行时上，经注入的 [`cyper::Client`](https://github.com/compio-rs/cyper)
  发请求，代理与连接复用由调用方掌控。

CRIA 原是 [CNMPlayer](https://github.com/professor-lee/CNMPlayer) 的网络层，保留提交历史从该仓库拆分而来。
CNMPlayer 是它的第一个使用方。并非所有接口都经过了真实服务验证。

> CRIA 是非官方项目，与网易云音乐无任何关联。使用前请阅读 [DISCLAIMER_zh.md](DISCLAIMER_zh.md)。

## 安装

crates.io 包名为 **`cria-api`**，代码中的导入名为 **`cria`**：

```toml
[dependencies]
cria-api = "0.1"
cyper = "0.9"
compio = { version = "0.19", features = ["macros"] }
```

如需试用尚未发布的改动，改为依赖本仓库并锁定提交：
`cria-api = { git = "https://github.com/alpaca-herd/cria", rev = "<commit>" }`。

构建需要 Rust 1.95 或更新版本（compio 依赖链用到 `std::cfg_select!`）；默认的 `native-tls` feature 还需要系统
OpenSSL 开发包（Debian/Ubuntu 为 `libssl-dev`，Arch 为 `openssl`）。

## 快速开始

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

完整示例见 [`examples/cloudsearch.rs`](examples/cloudsearch.rs)：`cargo run --example cloudsearch -- 海阔天空`。

接口返回 `Result<ApiResponse, NcmError>`，从 `body` 读取 JSON，`cookie` 保存响应 Cookie。字段和示例以
[Rust 接口文档](docs/API.md) 为准。`Ok` 和兼容状态 `status=200` **不代表业务成功**。`business_code()`
可读取数字或字符串形式的 `body.code`。仅在必须明确成功的步骤使用 `require_success()`，扫码轮询应区分 800–803。

连续翻页时只调用一次 `playlist_detail`，用 `PlaylistSnapshot::from_detail(&response)` 建立快照，随后调用
`playlist_tracks_page(&snapshot, offset, limit, &query)`，刷新时重建快照。单次取页可用 `playlist_track_all`。
除独立上传步骤外，还提供 `cloud`、`cloud_upload_token`、`cloud_upload_complete` 和 `playlist_cover_update_with_image`。
使用这些新增能力需要包含[未发布变更](CHANGELOG_zh.md)的源码版本。

## 客户端约定

- **运行时。** `ApiClient` 包装的 `cyper::Client` 是 `!Send`，请在创建它的 compio 运行时线程上使用。克隆开销很小，且共享同一会话。
- **网络配置。** 代理、DNS 与连接池在注入的 `cyper::Client` 上配置，`Query` 与请求选项不携带代理设置。库显式设置 User-Agent 和 Referer，客户端仍可补充其他默认请求头。
- **会话。** 未通过 `Query` 指定 cookie 的请求使用客户端会话，并把响应 `Set-Cookie` 合并回去（`Max-Age<=0` 或已过期的
  `Expires` 视为删除）。`set_cookie` / `clear_cookie` 整体替换或清空会话，此前发出的请求不会把旧 cookie 写回。
  用 `cookie()` 取出会话持久化，用 `cookie_value("MUSIC_U")` 判断是否登录。经 `Query` 传入的 cookie 只作用于该次请求。
- **设备身份。** `ApiClient::new` 会生成随机设备 ID。请持久化 `device_id()` 并在下次启动时用 `set_device_id` 恢复，
  再克隆客户端。公钥按设备缓存，临时 Cookie 请求可复用同设备公钥，不读写共享协商会话。
  复合操作中更换共享登录态会中止后续步骤，已经发出的请求不能撤回。
- **超时。** 每次 HTTP 交换（包括直连、每个上传分块）从连接到完整响应体共用一个期限，默认 `ApiClient::DEFAULT_TIMEOUT`
  （30 秒），可用 `set_timeout` 调整。超时返回 `NcmError::Timeout`。公钥注册单独计时，包含等待其他克隆的时间。
  可选的前置 token 请求最多等待 10 秒，失败时继续执行原请求。

## Cargo features

| Feature | 默认 | 作用 |
| --- | --- | --- |
| `native-tls` | 开 | 通过系统 TLS 实现访问 HTTPS（`cyper/native-tls`）。 |
| `gzip` | 开 | 接受并解码 gzip 压缩的 API 回包。 |
| `brotli` | 开 | 接受并解码 brotli 压缩的 API 回包。 |

使用 `--no-default-features` 仍能编译，但除非构建中另有 crate 为 `cyper` 开启 TLS 后端，否则无法访问 HTTPS 接口。

## 项目状态

- 最近发布版本 `0.1.1`，已发布到 [crates.io](https://crates.io/crates/cria-api)；API 文档见 [docs.rs](https://docs.rs/cria-api)。
- 版本在 GitHub 上打 tag，由 CI 发布到 crates.io；变更见 [CHANGELOG_zh.md](CHANGELOG_zh.md) 与 [GitHub Releases](https://github.com/alpaca-herd/cria/releases)。
- 与参考实现的差异及有意不移植的模块见[贡献指南](CONTRIBUTING_zh.md)。
- 集成测试使用本地 TCP 服务，不会访问真实服务。

## 参与贡献

分支规则、开发命令、CI 与接口移植方式见 [CONTRIBUTING_zh.md](CONTRIBUTING_zh.md)，社区行为准则见
[CODE_OF_CONDUCT_zh.md](CODE_OF_CONDUCT_zh.md)。

## 致谢

CRIA 建立在 NeteaseCloudMusicApi 系列项目与早期 Rust 移植 `ncm-api-rs` 的工作之上，
[ACKNOWLEDGEMENTS_zh.md](ACKNOWLEDGEMENTS_zh.md) 列出了它们及其许可声明。

## 许可证

[MIT](LICENSE)。通过本库访问的内容与服务不受该许可约束，详见 [DISCLAIMER_zh.md](DISCLAIMER_zh.md)。
