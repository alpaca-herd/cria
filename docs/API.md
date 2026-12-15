# CRIA 接口文档

CRIA（包名 `cria-api`，导入名 `cria`）由 CNMPlayer 独立维护，源自 [ncm-api-rs](https://github.com/imsyy/ncm-api-rs)，后者是 NeteaseCloudMusicApi Enhanced 的 Rust 移植。后续接口语义主要参考 [MFC-Creations/NeteaseCloudMusicApi](https://github.com/MFC-Creations/NeteaseCloudMusicApi)，不自动同步，也不依赖 Node.js 服务。以下以本仓库的 Rust 实现为准，包含[尚未发布的变更](../CHANGELOG_zh.md)。使用前请阅读[免责声明](../DISCLAIMER_zh.md)。

## 调用约定

安装、运行时与完整示例见 [README](../README_zh.md) 和 [cloudsearch.rs](../examples/cloudsearch.rs)。在创建客户端的 compio 运行时线程上使用它。以下代码片段分别演示一次调用，假定已导入 `cria::Query`、已创建 `client: cria::ApiClient`，所在函数支持 `?`：

```rust
use cria::{ApiClient, Query};

let http = cyper::Client::builder().build()?;
let client = ApiClient::new(None, http);
let query = Query::new().param("keywords", "海阔天空").param("limit", "5");
let response = client.cloudsearch(&query).await?;
response.require_success()?;
let songs = &response.body["result"]["songs"];
```

- 下列方法都在 `ApiClient` 上。**除另列签名外**，都使用 `(&self, query: &Query)`，均为异步并返回 `Result<ApiResponse>`，例如 `pub async fn cloudsearch(&self, query: &Query) -> Result<ApiResponse>`。这里 `Result<T>` 指 `cria::error::Result<T>`，错误类型为 `cria::NcmError`。无业务参数时仍传 `&Query::new()`；`inner_version` 不传参数，`eapi_decrypt` 为同步方法。
- `Query::param(self, key: &str, value: &str) -> Self` 接受字符串，键名区分大小写，重复设置以后值为准。必选参数是完成对应业务应提供的输入，不表示每项都在本地校验；可选参数的 `键=值` 标注省略时的默认值。`limit` / `size` 通常为条数，`offset` 为跳过的条数，不是页号；游标取自上一页。
- 示例中的资源 ID 仅演示格式。账号资料、验证码、上一步的标识、任务上下文等由调用方提供，文中逐例列出变量类型。写操作会真实改变远端状态，调用前确认目标和授权；不要照抄示例 ID 执行。仅上传有权处理的内容。
- **文件输入**：应用自行读取完整文件，按值传入 `Vec<u8>`，不是路径、Base64 或 `Query` 字段。文件名和内容不能为空；文件名应带扩展名，MIME 为 `Option<&str>`；音频默认 `audio/mpeg`，图片默认 `image/jpeg`，其他格式请明确提供。直连及上传步骤失败时应停止后续提交，不要盲目重试写操作。

### 结果与业务码

`ApiResponse` 包含 `status: i64`、`body: serde_json::Value`、`cookie: Vec<String>`。**`Ok(response)` 或 `response.status == 200` 不等于业务成功。** `status` 是兼容状态，不一定等于 HTTP 状态。普通网关请求优先按 `body.code` 映射，没有可解析业务码时才使用 HTTP 状态。`201`、`302`、`400`、`502` 和 `800` 至 `803` 映射成 `200`，但不据此改写 `body.code`。其他 `100..=599` 保留，范围外按 `400` 处理；普通网关请求的非 `200` 兼容状态转成 `Err`。本地方法、直连、跳转和复合方法另有结果约定，见各条目。

| 方法 | 何时使用 |
| --- | --- |
| `response.business_code() -> Option<i64>` | 读取顶层业务码，支持整数及十进制字符串；缺失或不可解析为 `None`。 |
| `cria::ApiResponse::business_code_in(body: &serde_json::Value) -> Option<i64>` | 用相同规则读取子结果，例如播放上报的两条日志。 |
| `response.require_success() -> Result<()>` | 需要明确成功才能继续时使用；仅 `status=200` 且业务码为 `Some(200)` 才通过。不能替代扫码状态、可用性、重定向或聚合子结果的判断。 |

网关根据业务码映射错误：`301` 对应 `AuthRequired`，`503` 对应 `RateLimited`。直连 HTTP（例如识曲、相关歌单、NOS 上传）遇到非 2xx 状态则返回 `NcmError::Api { code, .. }`，其中 `code` 为 HTTP 状态码，直连 `503` 不会映射为 `RateLimited`。

网关明文 JSON 解码失败返回 `ResponseDecode`，不回显正文；密文解码失败时会尝试明文 JSON，仍失败可返回 `Crypto`。其他错误包括本地参数错误 `InvalidParam`、传输错误 `Http` 和 `Timeout`。服务端可根据账号、权限和资源状态返回不同数据；不保证每个资源都有可用 URL。

### 客户端与请求选项

- `ApiClient::new(cookie: Option<String>, client: cyper::Client) -> Self`。代理、DNS 和连接池在 `cyper::Client` 上配置。CRIA 显式设置 User-Agent 与 Referer。默认启用 `native-tls`、`gzip`、`brotli`。
- 克隆共享登录会话。`set_cookie(&str)` 整体替换、`clear_cookie()` 清空；此前发出的请求不会再把旧 Cookie 写回。`cookie() -> Option<String>` 用于持久化会话，`cookie_value(&str) -> Option<String>` 读取单项。一般网关请求会合并响应 `Set-Cookie`，过期项按删除处理。`Query::cookie` 指定的临时 Cookie 不读写客户端登录会话。响应里的 `cookie` 不是完整会话，不要打印登录数据。
- 使用共享登录态的复合操作（如云盘导入、上传并发布、头像和封面更新）绑定开始时的登录代次。调用 `set_cookie`、`clear_cookie`，或网关响应更换、增删 `MUSIC_U` 后，后续步骤在发送前终止并返回 `NcmError::Unknown`。已发出的请求不能撤回；不要自动重试写操作。显式传入临时 Cookie 的操作独立于共享登录态。
- `device_id() -> &str` 返回当前设备标识，启动后可用 `set_device_id(String)` 恢复持久化的值；`set_anonymous_token(String)` 设置匿名令牌。设备 ID、匿名令牌和超时设置按值克隆，建议先配置再克隆。注册公钥按设备缓存，临时 Cookie 可共用同设备注册，但不读写共享协商会话。更换登录态或切换设备时不复用此前的协商会话。
- `set_timeout(std::time::Duration)` 设置单次 HTTP 交换的期限，默认 30 秒。从连接到读取完整正文共用一次期限，直连、上传分块、公钥注册分别计时，不是整个复合流程共用一次。等待其他克隆注册也受调用者自己的注册期限约束。可选前置令牌请求另有 10 秒上限。
- 底层入口为 `pub async fn request(&self, uri: &str, data: serde_json::Value, options: cria::RequestOption) -> Result<ApiResponse>`。`uri` 必须以 `/api/` 开头且后有端点名，`data` 必须是 JSON 对象。`RequestOption::default()` 使用 `CryptoType::Eapi`。与下文 `api` 方法不同，这里直接传 JSON 值，而非编码后的字符串。

### 写操作的方向参数

| 方法 | 允许值 |
| --- | --- |
| `album_sub`、`artist_sub`、`dj_sub`、`mv_sub`、`video_sub`、`broadcast_sub`、`follow`、`resource_like`、`comment_like` | 必传 `t=1` 执行，`t=0` 取消。 |
| `playlist_subscribe` | 必传 `t=1` 收藏，`t=0` 或 `t=2` 取消。 |
| `comment` | 必传 `t=1` 发送、`t=0` 删除或 `t=2` 回复。 |
| `playlist_tracks` | 必传 `op=add` 或 `op=del`。 |

以上必传的操作参数缺少、为空或不在允许值内时，在发起网络请求之前返回 `InvalidParam`。`like` 的 `like`、`dj_program` 的 `asc` 可省略，提供时只接受小写 `true`、`false` 或 `1`、`0`。其他方法的布尔参数不能一概套用此规则。

## 接口目录

- [登录与验证](#登录与验证)
- [用户与设备](#用户与设备)
- [歌曲与歌词](#歌曲与歌词)
- [搜索与听歌识曲](#搜索与听歌识曲)
- [歌单](#歌单)
- [评论与点赞](#评论与点赞)
- [歌手](#歌手)
- [专辑与数字专辑](#专辑与数字专辑)
- [MV 与视频](#mv-与视频)
- [电台与节目](#电台与节目)
- [声音与播客](#声音与播客)
- [推荐与私人漫游](#推荐与私人漫游)
- [排行榜](#排行榜)
- [云盘](#云盘)
- [私信与动态](#私信与动态)
- [最近播放与听歌足迹](#最近播放与听歌足迹)
- [会员与签到](#会员与签到)
- [云贝与广告](#云贝与广告)
- [曲风与乐谱](#曲风与乐谱)
- [音乐人与创作者](#音乐人与创作者)
- [粉丝中心与乐迷团](#粉丝中心与乐迷团)
- [云小编与百科](#云小编与百科)
- [一起听](#一起听)
- [广播电台](#广播电台)
- [助眠解压](#助眠解压)
- [首页与其他](#首页与其他)
- [通用请求与本地工具](#通用请求与本地工具)

## 登录与验证

### 初始化昵称

**方法名 :** `activate_init_profile`

**必选参数 :** `nickname`

```rust
let query = Query::new().param("nickname", "testUser2019");
let response = client.activate_init_profile(&query).await?;
```

### 邮箱登录

**方法名 :** `login`

**必选参数 :** `email`、`password` 或 `md5_password`

提供邮箱以及原密码或其 MD5 字符串，优先读取 `md5_password`。账号或密码错误可能返回 `status=200`、`body.code=502`。

示例输入：`email`、`password` 为 `&str`。

```rust
let query = Query::new().param("email", email).param("password", password);
let response = client.login(&query).await?;
```

### 手机登录

**方法名 :** `login_cellphone`

**必选参数 :** `phone`、`captcha` 或 `password` 或 `md5_password`

**可选参数 :** `countrycode=86`、`sca`

按 `captcha`、`md5_password`、`password` 的顺序选择认证方式。`countrycode` 是国家或地区码，`sca` 是额外安全验证码。

示例输入：`phone`、`captcha` 为 `&str`。

```rust
let query = Query::new().param("phone", phone).param("captcha", captcha);
let response = client.login_cellphone(&query).await?;
```

### 申请扫码登录 key

**方法名 :** `login_qr_key`

无需额外的 `Query` 业务参数。

直接返回登录服务的响应，取 `body.unikey` 用于创建链接及后续轮询。

```rust
let query = Query::new();
let response = client.login_qr_key(&query).await?;
let key = response.body["unikey"].as_str();
```

### 生成登录链接

**方法名 :** `login_qr_create`

**必选参数 :** `key`

用 `login_qr_key` 获取的 `key` 在本地生成 `body.data.qrurl`。`body.data.qrimg` 恒为空字符串，不生成图片或 Base64，也不读取 `qrimg` 参数；由应用把链接渲染成二维码。

示例输入：`key` 为 `&str`。

```rust
let query = Query::new().param("key", key);
let response = client.login_qr_create(&query).await?;
let qr_url = response.body["data"]["qrurl"].as_str();
```

### 轮询扫码登录状态

**方法名 :** `login_qr_check`

**必选参数 :** `key`

传申请登录链接时的同一个 `key`。读取 `business_code()`：`800` 已过期，`801` 等待扫码，`802` 待确认，`803` 已授权。不要把 `status=200` 当作已登录，也不要对轮询调用 `require_success()`。

示例输入：`key` 为 `&str`。

```rust
let query = Query::new().param("key", key);
let response = client.login_qr_check(&query).await?;
let authorized = response.business_code() == Some(803);
```

### 刷新登录

**方法名 :** `login_refresh`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.login_refresh(&query).await?;
```

### 登录状态

**方法名 :** `login_status`

无需额外的 `Query` 业务参数。

读取 `body.account`、`body.profile` 判断是否存在有效登录用户。

```rust
let query = Query::new();
let response = client.login_status(&query).await?;
```

### 退出登录

**方法名 :** `logout`

无需额外的 `Query` 业务参数。

向服务请求退出。若要无条件清除本地会话，另调用 `client.clear_cookie()`。

```rust
let query = Query::new();
let response = client.logout(&query).await?;
```

### 游客登录

**方法名 :** `register_anonimous`

无需额外的 `Query` 业务参数。

返回游客注册响应，并在对象正文中加入 `cookie` 字段。请勿输出会话数据。

```rust
let query = Query::new();
let response = client.register_anonimous(&query).await?;
```

### 手机号注册或修改密码

**方法名 :** `register_cellphone`

**必选参数 :** `captcha`、`phone`、`password`、`nickname`

**可选参数 :** `countrycode=86`

`phone` 是手机号，`captcha` 为本次短信验证码。注册和修改密码都会改变账户信息。

示例输入：`phone`、`password`、`captcha` 为 `&str`。

```rust
let query = Query::new()
    .param("phone", phone)
    .param("password", password)
    .param("captcha", captcha)
    .param("nickname", "夏日听风");
let response = client.register_cellphone(&query).await?;
```

### 发送安全验证码

**方法名 :** `captcha_safe_sent`

**可选参数 :** `ctcode=86`

```rust
let query = Query::new().param("ctcode", "86");
let response = client.captcha_safe_sent(&query).await?;
```

### 发送短信验证码

**方法名 :** `captcha_sent`

**必选参数 :** `phone`

**可选参数 :** `ctcode=86`

示例输入：`phone` 为 `&str`。

```rust
let query = Query::new().param("phone", phone);
let response = client.captcha_sent(&query).await?;
```

### 发送短信验证码（v1）

**方法名 :** `captcha_sent_v1`

**必选参数 :** `phone`

**可选参数 :** `ctcode=86`

`phone` 是接收验证码的手机号，`ctcode` 是国家或地区码。

示例输入：`phone` 为 `&str`。

```rust
let query = Query::new().param("phone", phone);
let response = client.captcha_sent_v1(&query).await?;
```

### 验证验证码

**方法名 :** `captcha_verify`

**必选参数 :** `phone`、`captcha`

**可选参数 :** `ctcode=86`

示例输入：`phone`、`captcha` 为 `&str`。

```rust
let query = Query::new().param("phone", phone).param("captcha", captcha);
let response = client.captcha_verify(&query).await?;
```

### 检测手机号码是否已注册

**方法名 :** `cellphone_existence_check`

**必选参数 :** `phone`

**可选参数 :** `countrycode`

未提供 `countrycode` 时发送空串。如需特定区号，请显式传入。

示例输入：`phone` 为 `&str`。

```rust
let query = Query::new().param("phone", phone).param("countrycode", "86");
let response = client.cellphone_existence_check(&query).await?;
```

### 重复昵称检测

**方法名 :** `nickname_check`

**必选参数 :** `nickname`

```rust
let query = Query::new().param("nickname", "binaryify");
let response = client.nickname_check(&query).await?;
```

### 生成安全验证链接

**方法名 :** `verify_get_qr`

**必选参数 :** `vid`、`type`、`token`、`evid`、`sign`

从当前验证流程取得参数；返回 `body.data.qrCode` 与 `body.data.qrurl`，`qrimg` 为空字符串。与扫码登录的 `key` 不通用。

示例输入：`event_id`、`sign`、`verify_id`、`verify_type`、`verify_token` 为 `&str`。

```rust
let query = Query::new()
    .param("evid", event_id)
    .param("sign", sign)
    .param("vid", verify_id)
    .param("type", verify_type)
    .param("token", verify_token);
let response = client.verify_get_qr(&query).await?;
let qr_code = response.body["data"]["qrCode"].as_str();
```

### 查询安全验证扫码状态

**方法名 :** `verify_qrcodestatus`

**必选参数 :** `qr`

将 `verify_get_qr` 返回的 `body.data.qrCode` 放在 `qr` 中。

示例输入：`qr_code` 为 `&str`。

```rust
let query = Query::new().param("qr", qr_code);
let response = client.verify_qrcodestatus(&query).await?;
```

## 用户与设备

### 强制下线设备

**方法名 :** `device_kickoff`

**必选参数 :** `deviceKey`

**可选参数 :** `captcha`

`deviceKey` 取自要移除的设备；按实际要求提供 `captcha`。

示例输入：`device_key`、`captcha` 为 `&str`。

```rust
let query = Query::new().param("deviceKey", device_key).param("captcha", captcha);
let response = client.device_kickoff(&query).await?;
```

### 登录设备列表

**方法名 :** `device_list`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.device_list(&query).await?;
```

### 上报设备中心设备名称

**方法名 :** `deviceinfo_center_upload`

**必选参数 :** `deviceName` 或 `name`

优先取非空 `deviceName`，其次取 `name`，去除首尾空白后不能为空。

```rust
let query = Query::new().param("deviceName", "书房电脑");
let response = client.deviceinfo_center_upload(&query).await?;
```

### 上传图片并更新头像

**方法名 :** `avatar_upload`

**签名 :** `pub async fn avatar_upload(&self, query: &Query, img_data: Vec<u8>) -> Result<ApiResponse>`

**可选参数 :** `img_name=avatar.jpg`、`img_mimetype=image/jpeg`

图片字节通过 `img_data: Vec<u8>` 单独传入。先上传图片再更新账号头像，返回顶层 `body.imgId` 和 `body.url_pre`。

示例输入：`image_bytes` 为 `Vec<u8>`。

```rust
let query = Query::new().param("img_name", "avatar.jpg").param("img_mimetype", "image/jpeg");
let response = client.avatar_upload(&query, image_bytes).await?;
let avatar_id = &response.body["imgId"];
```

### 关注/取消关注用户

**方法名 :** `follow`

**必选参数 :** `id`、`t`

`id` 是目标用户 ID。`t=1` 关注，`t=0` 取消关注；缺失、空串或其他值在发送前返回 `InvalidParam`。

```rust
let query = Query::new().param("id", "32953014").param("t", "1");
let response = client.follow(&query).await?;
```

### 根据 nickname 获取 userid

**方法名 :** `get_userids`

**必选参数 :** `nicknames`

多个昵称用分号分隔。

```rust
let query = Query::new().param("nicknames", "test1;test2");
let response = client.get_userids(&query).await?;
```

### 更换绑定手机

**方法名 :** `rebind`

**必选参数 :** `phone`、`captcha`、`oldcaptcha`

**可选参数 :** `ctcode=86`

`phone` 为新号码，`captcha` 为新号码验证码，`oldcaptcha` 为原号码验证码。

示例输入：`new_phone`、`new_captcha`、`old_captcha` 为 `&str`。

```rust
let query = Query::new()
    .param("phone", new_phone)
    .param("captcha", new_captcha)
    .param("oldcaptcha", old_captcha);
let response = client.rebind(&query).await?;
```

### 设置

**方法名 :** `setting`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.setting(&query).await?;
```

### 获取当前登录账号

**方法名 :** `user_account`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.user_account(&query).await?;
```

### 按用户获取电台

**方法名 :** `user_audio`

**必选参数 :** `uid`

```rust
let query = Query::new().param("uid", "32953014");
let response = client.user_audio(&query).await?;
```

### 获取用户绑定信息

**方法名 :** `user_binding`

**必选参数 :** `uid`

```rust
let query = Query::new().param("uid", "32953014");
let response = client.user_binding(&query).await?;
```

### 用户绑定手机

**方法名 :** `user_bindingcellphone`

**必选参数 :** `phone`、`captcha`

**可选参数 :** `password`、`countrycode=86`

示例输入：`phone`、`captcha` 为 `&str`。

```rust
let query = Query::new().param("phone", phone).param("captcha", captcha);
let response = client.user_bindingcellphone(&query).await?;
```

### 获取用户历史评论

**方法名 :** `user_comment_history`

**必选参数 :** `uid`

**可选参数 :** `limit=10`、`time=0`

```rust
let query = Query::new().param("uid", "32953014");
let response = client.user_comment_history(&query).await?;
```

### 获取用户详情

**方法名 :** `user_detail`

**必选参数 :** `uid`

```rust
let query = Query::new().param("uid", "32953014");
let response = client.user_detail(&query).await?;
```

### 获取用户详情（新版）

**方法名 :** `user_detail_new`

**必选参数 :** `uid`

```rust
let query = Query::new().param("uid", "32953014");
let response = client.user_detail_new(&query).await?;
```

### 分页获取用户电台

**方法名 :** `user_dj`

**必选参数 :** `uid`

**可选参数 :** `limit=30`、`offset=0`

```rust
let query = Query::new().param("uid", "32953014");
let response = client.user_dj(&query).await?;
```

### 获取用户动态

**方法名 :** `user_event`

**必选参数 :** `uid`

**可选参数 :** `lasttime=-1`、`limit=30`

下一页传上次返回的 `lasttime`。

```rust
let query = Query::new().param("uid", "32953014");
let response = client.user_event(&query).await?;
```

### 汇总当前登录用户的动态

**方法名 :** `user_event_all`

无需额外的 `Query` 业务参数。

先查当前账号，再按每页 100 条、最多 1000 页收集动态，调用者不传 `uid`、`limit` 或 `lasttime`。有 ID 的事件按 ID 去重，无 ID 的保留。`body.events` 是实际取得的列表；`size` 来自首屏，`retrievedCount` 是去重后条数，`unavailableCount`、`sizeMismatch` 可用于判断差异，另有 `pageCount`、`more` 和 `lasttime`。

账号或分页业务失败时停止，保留失败正文和已收集的 Cookie；账号查询失败不会统一改成未登录。取不到用户 ID 时返回 `status=401`，游标缺失、重复或达到页数上限仍有下一页时返回 `status=502`，不会把部分结果当作完整列表。请求本身的错误通过 `Err` 返回。

```rust
let query = Query::new();
let response = client.user_event_all(&query).await?;
response.require_success()?;
let events = &response.body["events"];
```

### 当前账号关注的用户/歌手

**方法名 :** `user_follow_mixed`

**可选参数 :** `size=30`、`cursor=0`、`scene=0`

`scene=0` 全部、`1` 歌手、`2` 用户；下一页回传 `cursor`。

```rust
let query = Query::new().param("scene", "1");
let response = client.user_follow_mixed(&query).await?;
```

### 获取用户粉丝列表

**方法名 :** `user_followeds`

**必选参数 :** `uid`

**可选参数 :** `limit=30`、`offset=0`

```rust
let query = Query::new().param("uid", "32953014");
let response = client.user_followeds(&query).await?;
```

### 获取用户关注列表

**方法名 :** `user_follows`

**必选参数 :** `uid`

**可选参数 :** `offset=0`、`limit=30`

```rust
let query = Query::new().param("uid", "32953014");
let response = client.user_follows(&query).await?;
```

### 获取用户等级信息

**方法名 :** `user_level`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.user_level(&query).await?;
```

### 用户徽章

**方法名 :** `user_medal`

**必选参数 :** `uid`

```rust
let query = Query::new().param("uid", "32953014");
let response = client.user_medal(&query).await?;
```

### 用户是否互相关注

**方法名 :** `user_mutualfollow_get`

**必选参数 :** `uid`

```rust
let query = Query::new().param("uid", "32953014");
let response = client.user_mutualfollow_get(&query).await?;
```

### 用户的收藏歌单列表

**方法名 :** `user_playlist_collect`

**必选参数 :** `uid`

**可选参数 :** `limit=100`、`offset=0`

```rust
let query = Query::new().param("uid", "32953014");
let response = client.user_playlist_collect(&query).await?;
```

### 用户的创建歌单列表

**方法名 :** `user_playlist_create`

**必选参数 :** `uid`

**可选参数 :** `limit=100`、`offset=0`

```rust
let query = Query::new().param("uid", "32953014");
let response = client.user_playlist_create(&query).await?;
```

### 获取用户播放记录

**方法名 :** `user_record`

**必选参数 :** `uid`

**可选参数 :** `type=0`

`type=1` 查最近一周（`weekData`），`0` 查全部（`allData`）。

```rust
let query = Query::new().param("uid", "32953014").param("type", "1");
let response = client.user_record(&query).await?;
```

### 用户更换绑定手机

**方法名 :** `user_replacephone`

**必选参数 :** `phone`、`oldcaptcha`、`captcha`

**可选参数 :** `countrycode=86`

`phone` 为新号码，`captcha` 为新号码验证码，`oldcaptcha` 为原号码验证码。

示例输入：`new_phone`、`new_captcha`、`old_captcha` 为 `&str`。

```rust
let query = Query::new()
    .param("phone", new_phone)
    .param("captcha", new_captcha)
    .param("oldcaptcha", old_captcha);
let response = client.user_replacephone(&query).await?;
```

### 用户状态

**方法名 :** `user_social_status`

**必选参数 :** `uid`

```rust
let query = Query::new().param("uid", "32953014");
let response = client.user_social_status(&query).await?;
```

### 用户状态 - 编辑

**方法名 :** `user_social_status_edit`

**必选参数 :** `type`、`iconUrl`、`content`、`actionUrl`

使用 `user_social_status_support` 返回的状态类型、图标、文案和跳转地址；缺少的字段会写为空串。

示例输入：`status_type`、`icon_url`、`status_text`、`action_url` 为 `&str`。

```rust
let query = Query::new()
    .param("type", status_type)
    .param("iconUrl", icon_url)
    .param("content", status_text)
    .param("actionUrl", action_url);
let response = client.user_social_status_edit(&query).await?;
```

### 用户状态 - 相同状态的用户

**方法名 :** `user_social_status_rcmd`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.user_social_status_rcmd(&query).await?;
```

### 用户状态 - 支持设置的状态

**方法名 :** `user_social_status_support`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.user_social_status_support(&query).await?;
```

### 用户的歌单、收藏、MV 与电台数量

**方法名 :** `user_subcount`

无需额外的 `Query` 业务参数。

汇总当前登录用户的歌单、收藏等数量。

```rust
let query = Query::new();
let response = client.user_subcount(&query).await?;
```

### 更新用户信息

**方法名 :** `user_update`

**必选参数 :** `gender`、`birthday`、`nickname`、`province`、`city`、`signature`

`gender`：`0` 保密、`1` 男、`2` 女；`birthday` 为毫秒时间戳，`province` 和 `city` 为地区编码。缺省字段会写为空串。

```rust
let query = Query::new()
    .param("gender", "0")
    .param("signature", "记录每一次聆听")
    .param("city", "440300")
    .param("nickname", "夏日听风")
    .param("birthday", "946684800000")
    .param("province", "440000");
let response = client.user_update(&query).await?;
```

## 歌曲与歌词

`br` 是目标码率，单位为 bit/s，例如 `320000`。播放与下载是不同接口，允许的音质以及返回完整音频、试听片段还是空链接，取决于服务端授权。

### 检查单曲是否可用

**方法名 :** `check_music`

**必选参数 :** `id`

**可选参数 :** `br=999000`

`id` 是单个整数，缺失或解析失败按 `0` 处理。保留原始 `code`、`data` 等字段；仅当 `body.code` 和 `body.data[0].code` 都为 `200`（数字或数字字符串）时，`body.success` 为 `true`。原 `message` 非空时保留，否则补为 `ok` 或 `亲爱的,暂无版权`。请读 `success` 判断可用性。

```rust
let query = Query::new().param("id", "1969519579");
let response = client.check_music(&query).await?;
let playable = response.body["success"].as_bool() == Some(true);
```

### 喜欢或取消喜欢歌曲

**方法名 :** `like`

**必选参数 :** `id`

**可选参数 :** `like=true`

`like=true` 或 `1` 表示喜欢，`false` 或 `0` 表示取消；省略为喜欢。其他值（包括空串）在发送前返回 `InvalidParam`。

```rust
let query = Query::new().param("id", "347230").param("like", "1");
let response = client.like(&query).await?;
```

### 红心与取消红心（v1）

**方法名 :** `like_v1`

**必选参数 :** `id`

**可选参数 :** `like=true`

本方法只有 `like=false` 才取消；省略或传入其他字符串（包括 `0`）均为喜欢。不要套用 `like` 方法的严格布尔规则。

```rust
let query = Query::new().param("id", "186016").param("like", "false");
let response = client.like_v1(&query).await?;
```

### 喜欢音乐列表

**方法名 :** `likelist`

**必选参数 :** `uid`

`uid` 是用户 ID。返回该用户喜欢的歌曲 ID 列表。

```rust
let query = Query::new().param("uid", "32953014");
let response = client.likelist(&query).await?;
```

### 获取歌词

**方法名 :** `lyric`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "33894312");
let response = client.lyric(&query).await?;
```

### 获取逐字歌词

**方法名 :** `lyric_new`

**必选参数 :** `id`

逐字歌词见 `body.yrc`；并非所有歌曲都提供此字段。

```rust
let query = Query::new().param("id", "1824020871");
let response = client.lyric_new(&query).await?;
```

### 提交歌曲播放状态

**方法名 :** `relay_play_state_submit`

**必选参数 :** `id`

**可选参数 :** `sessionId`、`progress=0`、`playMode=list_loop`、`type=song`

`id` 不能为空。省略或传空 `sessionId` 时生成随机会话 ID。`progress` 接受有限数值，无法解析时使用 `0`。

```rust
let query = Query::new().param("id", "186016");
let response = client.relay_play_state_submit(&query).await?;
```

### 上报播放记录

**方法名 :** `scrobble`

**必选参数 :** `id`、`sourceid`

**可选参数 :** `end=playend`、`time=0`

`id` 为歌曲 ID，`sourceid` 为来源歌单或专辑 ID，`time` 是实际播放秒数，`end` 是结束原因。先发 `startplay`，再发 `play`；请求出错时传播错误。两次都得到响应时按顺序合并响应 Cookie，外层固定为 `code=200`、`data="success"`，不保证两条记录都计入。分别检查 `body.details.startplay` 与 `body.details.play` 的业务码。

```rust
let query = Query::new()
    .param("id", "518066366")
    .param("sourceid", "36780169")
    .param("time", "291")
    .param("end", "playend");
let response = client.scrobble(&query).await?;
let details = &response.body["details"];
let recorded = cria::ApiResponse::business_code_in(&details["startplay"]) == Some(200)
    && cria::ApiResponse::business_code_in(&details["play"]) == Some(200);
```

### 副歌时间

**方法名 :** `song_chorus`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "2058263032");
let response = client.song_chorus(&query).await?;
```

### 灰色歌曲的其他版本推荐

**方法名 :** `song_copyright_rcmd`

**必选参数 :** `songid` 或 `id`

优先读取非空 `songid`，否则读取 `id`。

```rust
let query = Query::new().param("songid", "186016");
let response = client.song_copyright_rcmd(&query).await?;
```

### 歌曲创作者信息

**方法名 :** `song_creators`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "186016");
let response = client.song_creators(&query).await?;
```

### 获取歌曲详情

**方法名 :** `song_detail`

**必选参数 :** `ids`

`ids` 是逗号分隔的歌曲 ID，不带方括号。独立调用使用 weapi；歌单分页方法使用 eapi。

```rust
let query = Query::new().param("ids", "347230,347231");
let response = client.song_detail(&query).await?;
```

### 会员下载歌曲记录

**方法名 :** `song_downlist`

**可选参数 :** `limit=20`、`offset=0`

```rust
let query = Query::new();
let response = client.song_downlist(&query).await?;
```

### 按码率获取单曲下载链接

**方法名 :** `song_download_url`

**必选参数 :** `id`

**可选参数 :** `br=999000`

```rust
let query = Query::new().param("id", "1969519579");
let response = client.song_download_url(&query).await?;
```

### 按音质获取单曲下载链接

**方法名 :** `song_download_url_v1`

**必选参数 :** `id`

**可选参数 :** `level=standard`

`level` 取值见 `song_url_v1`，可用音质以服务端为准。

```rust
let query = Query::new().param("id", "2155423468").param("level", "hires");
let response = client.song_download_url_v1(&query).await?;
```

### 歌曲动态封面

**方法名 :** `song_dynamic_cover`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "2101179024");
let response = client.song_dynamic_cover(&query).await?;
```

### 按用户喜欢或取消喜欢歌曲

**方法名 :** `song_like`

**必选参数 :** `id`

**可选参数 :** `like=true`、`uid`

本方法只有 `like=false` 才取消；省略或传入其他字符串（包括 `0`）均为喜欢。不要套用 `like` 方法的严格布尔规则。

```rust
let query = Query::new().param("id", "186016").param("like", "false");
let response = client.song_like(&query).await?;
```

### 批量查询歌曲红心状态

**方法名 :** `song_like_check`

**必选参数 :** `ids`

`ids` 传 JSON 数组字符串，保留方括号。

```rust
let query = Query::new().param("ids", "[2058263032,1497529942]");
let response = client.song_like_check(&query).await?;
```

### 歌词摘录 - 歌词摘录信息

**方法名 :** `song_lyrics_mark`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "2058263032");
let response = client.song_lyrics_mark(&query).await?;
```

### 歌词摘录 - 添加/修改摘录歌词

**方法名 :** `song_lyrics_mark_add`

**必选参数 :** `id`、`data`

**可选参数 :** `markId`

`data` 是摘录对象的 JSON 数组字符串。修改已有摘录时传 `markId`。

```rust
let query = Query::new()
    .param("id", "2058263032")
    .param("data", r#"[{"translateType":1,"startTimeStamp":800,"translateLyricsText":"清晨","originalLyricsText":"Morning"}]"#);
let response = client.song_lyrics_mark_add(&query).await?;
```

### 歌词摘录 - 删除摘录歌词

**方法名 :** `song_lyrics_mark_del`

**必选参数 :** `id`

这里的 `id` 是摘录 ID，不是歌曲 ID。

```rust
let query = Query::new().param("id", "2083850");
let response = client.song_lyrics_mark_del(&query).await?;
```

### 歌词摘录 - 我的歌词本

**方法名 :** `song_lyrics_mark_user_page`

**可选参数 :** `limit=10`、`offset=0`

```rust
let query = Query::new();
let response = client.song_lyrics_mark_user_page(&query).await?;
```

### 会员本月下载歌曲记录

**方法名 :** `song_monthdownlist`

**可选参数 :** `limit=20`、`offset=0`

```rust
let query = Query::new();
let response = client.song_monthdownlist(&query).await?;
```

### 歌曲音质详情

**方法名 :** `song_music_detail`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "2082700997");
let response = client.song_music_detail(&query).await?;
```

### 调整歌曲顺序

**方法名 :** `song_order_update`

**必选参数 :** `pid`、`ids`

`pid` 为歌单 ID，`ids` 是按新顺序排列的歌曲 ID 的 JSON 数组字符串。

```rust
let query = Query::new().param("pid", "2039116066").param("ids", "[5268328,1219871]");
let response = client.song_order_update(&query).await?;
```

### 已购单曲

**方法名 :** `song_purchased`

**可选参数 :** `limit=20`、`offset=0`

```rust
let query = Query::new().param("limit", "10");
let response = client.song_purchased(&query).await?;
```

### 歌曲红心数量

**方法名 :** `song_red_count`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "186016");
let response = client.song_red_count(&query).await?;
```

### 已购买单曲下载记录

**方法名 :** `song_singledownlist`

**可选参数 :** `limit=20`、`offset=0`

```rust
let query = Query::new();
let response = client.song_singledownlist(&query).await?;
```

### 按码率获取播放链接

**方法名 :** `song_url`

**必选参数 :** `id`

**可选参数 :** `br=999000`

`id` 支持多个 ID，以逗号分隔；去掉首尾空白并忽略空项。批量返回的 `body.data` 按 ID 在请求中首次出现的位置稳定排序。同 ID 的多条响应都保留，未知 ID 或缺少 ID 的项置于末尾，不为缺项或重复请求补造数据。请检查每项的 `code` 和 `url`。

```rust
let query = Query::new().param("id", "347230,186016").param("br", "320000");
let response = client.song_url(&query).await?;
let tracks = &response.body["data"];
```

### 按音质获取播放链接

**方法名 :** `song_url_v1`

**必选参数 :** `id`

**可选参数 :** `level=standard`、`immerseType=c51`

`id` 传歌曲 ID（多个以逗号分隔，不带方括号）。`level` 可传 `standard`、`higher`、`exhigh`、`lossless`、`hires`、`jyeffect`、`vivid`、`sky`、`dolby`、`jymaster`。仅 `sky` 读取 `immerseType`；`vivid` 使用特定客户端参数。首次使用 xeapi 时由客户端协商密钥。

```rust
let query = Query::new().param("id", "1969519579").param("level", "exhigh");
let response = client.song_url_v1(&query).await?;
```

### 解析单曲跳转地址

**方法名 :** `song_url_v1_302`

**必选参数 :** `id`

**可选参数 :** `level=standard`

只传一个歌曲 ID。先取下载链接，响应中没有 URL 时再取播放链接；有链接时返回 `status=302`、`body.redirectUrl`，不替调用方跳转。两步都没有链接时返回第二步响应。 此处的 `302` 是方法构造的跳转结果，不是网关业务码映射。

```rust
let query = Query::new().param("id", "1969519579").param("level", "exhigh");
let response = client.song_url_v1_302(&query).await?;
let target = response.body["redirectUrl"].as_str();
```

### 歌曲百科

**方法名 :** `song_wiki_info`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "186016");
let response = client.song_wiki_info(&query).await?;
```

### 歌曲百科摘要

**方法名 :** `song_wiki_summary`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "1958384591");
let response = client.song_wiki_summary(&query).await?;
```

## 搜索与听歌识曲

### 云搜索

**方法名 :** `cloudsearch`

**必选参数 :** `keywords`

**可选参数 :** `type=1`、`limit=30`、`offset=0`

查询 `/api/cloudsearch/pc`，搜索类型见 `search`。本方法不对声音搜索做单独分流。

```rust
let query = Query::new().param("keywords", "海阔天空");
let response = client.cloudsearch(&query).await?;
```

### 普通搜索

**方法名 :** `search`

**必选参数 :** `keywords`

**可选参数 :** `type=1`、`limit=30`、`offset=0`

`type`：`1` 单曲、`10` 专辑、`100` 歌手、`1000` 歌单、`1002` 用户、`1004` MV、`1006` 歌词、`1009` 电台、`1014` 视频、`1018` 综合、`2000` 声音。`2000` 单独请求声音搜索。

```rust
let query = Query::new().param("keywords", "海阔天空").param("type", "1").param("limit", "30");
let response = client.search(&query).await?;
```

### 默认搜索关键词

**方法名 :** `search_default`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.search_default(&query).await?;
```

### 热搜列表(简略)

**方法名 :** `search_hot`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.search_hot(&query).await?;
```

### 热搜列表(详细)

**方法名 :** `search_hot_detail`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.search_hot_detail(&query).await?;
```

### 按歌词搜索

**方法名 :** `search_lyric`

**必选参数 :** `keyword` 或 `keywords`

**可选参数 :** `limit=30`、`offset=0`

优先读非空的 `keyword`，否则读 `keywords`。

```rust
let query = Query::new().param("keyword", "海阔天空");
let response = client.search_lyric(&query).await?;
```

### 本地歌曲文件匹配网易云歌曲信息

**方法名 :** `search_match`

**必选参数 :** `title`、`album`、`artist`、`duration`、`md5`

传入本地文件的曲名、专辑、歌手、时长和 MD5；`duration` 用整数秒，小数字符串会按 `0` 处理。不上传文件本身。

示例输入：`album_name`、`audio_md5` 为 `&str`。

```rust
let query = Query::new()
    .param("title", "富士山下")
    .param("album", album_name)
    .param("artist", "陈奕迅")
    .param("duration", "259")
    .param("md5", audio_md5);
let response = client.search_match(&query).await?;
```

### 搜索多重匹配

**方法名 :** `search_multimatch`

**必选参数 :** `keywords`

**可选参数 :** `type=1`

```rust
let query = Query::new().param("keywords", "海阔天空");
let response = client.search_multimatch(&query).await?;
```

### 新版单曲搜索（分页）

**方法名 :** `search_song_list_page`

**必选参数 :** `keyword` 或 `keywords`

**可选参数 :** `scene=normal`、`limit=30`、`offset=0`

优先读非空的 `keyword`，否则读 `keywords`。

```rust
let query = Query::new().param("keyword", "海阔天空").param("limit", "10");
let response = client.search_song_list_page(&query).await?;
```

### 搜索建议

**方法名 :** `search_suggest`

**必选参数 :** `keywords`

**可选参数 :** `type`

`type=mobile` 取移动端建议，其他值取网页端建议。

```rust
let query = Query::new().param("keywords", "海阔天空");
let response = client.search_suggest(&query).await?;
```

### 移动端搜索联想

**方法名 :** `search_suggest_mobile`

**必选参数 :** `keyword` 或 `keywords`

优先读非空的 `keyword`，否则读 `keywords`。

```rust
let query = Query::new().param("keyword", "海阔天空");
let response = client.search_suggest_mobile(&query).await?;
```

### 搜索建议（PC 端）

**方法名 :** `search_suggest_pc`

**必选参数 :** `keyword`

```rust
let query = Query::new().param("keyword", "海阔天空");
let response = client.search_suggest_pc(&query).await?;
```

### 按音频指纹识曲

**方法名 :** `audio_match`

**必选参数 :** `duration`、`audioFP`

`duration` 是录音秒数，`audioFP` 是调用方从同一段录音计算的音频指纹。传原始指纹字符串，客户端负责 URL 编码，不接受音频文件路径或字节。结果见 `body.data`。

示例输入：`audio_fingerprint` 为 `&str`。

```rust
let query = Query::new().param("duration", "30").param("audioFP", audio_fingerprint);
let response = client.audio_match(&query).await?;
```

## 歌单

### 歌单分类列表

**方法名 :** `playlist_category_list`

**可选参数 :** `cat=全部`、`limit=24`

```rust
let query = Query::new().param("cat", "华语").param("limit", "10");
let response = client.playlist_category_list(&query).await?;
```

### 歌单分类

**方法名 :** `playlist_catlist`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.playlist_catlist(&query).await?;
```

### 新建歌单

**方法名 :** `playlist_create`

**必选参数 :** `name`

**可选参数 :** `privacy=0`、`type=NORMAL`

`privacy=10` 建立隐私歌单。`type` 可选 `NORMAL`、`VIDEO`、`SHARED`。

```rust
let query = Query::new().param("name", "夜读").param("privacy", "10");
let response = client.playlist_create(&query).await?;
```

### 删除歌单

**方法名 :** `playlist_delete`

**必选参数 :** `id`

`id` 可传多个歌单 ID，以逗号分隔。此操作删除歌单，不是取消收藏。

```rust
let query = Query::new().param("id", "2947311456");
let response = client.playlist_delete(&query).await?;
```

### 更新歌单名

**方法名 :** `playlist_name_update`

**必选参数 :** `id`、`name`

```rust
let query = Query::new().param("id", "24381616").param("name", "夜读");
let response = client.playlist_name_update(&query).await?;
```

### 更新歌单描述

**方法名 :** `playlist_desc_update`

**必选参数 :** `id`、`desc`

```rust
let query = Query::new().param("id", "24381616").param("desc", "适合夜读的轻音乐");
let response = client.playlist_desc_update(&query).await?;
```

### 更新歌单标签

**方法名 :** `playlist_tags_update`

**必选参数 :** `id`、`tags`

多个标签用分号分隔。

```rust
let query = Query::new().param("id", "24381616").param("tags", "学习");
let response = client.playlist_tags_update(&query).await?;
```

### 更新歌单

**方法名 :** `playlist_update`

**必选参数 :** `id`、`name`、`desc`、`tags`

批量提交名称、描述和标签；缺省字符串会被当作空串。多个标签用分号分隔。只改一项时使用对应的单项更新方法，并分别检查批量回包的各个子结果。

```rust
let query = Query::new()
    .param("id", "24381616")
    .param("name", "夜读")
    .param("desc", "适合夜读的轻音乐")
    .param("tags", "学习;放松");
let response = client.playlist_update(&query).await?;
```

### 用已有图片更新歌单封面

**方法名 :** `playlist_cover_update`

**必选参数 :** `id`、`coverImgId`

`id` 是歌单 ID，`coverImgId` 是已有图片 ID（示例中的 `image_id`），二者都必须提供。本方法不接收图片；有新文件时调用 `playlist_cover_update_with_image`。

示例输入：`image_id` 为 `&str`。

```rust
let query = Query::new().param("id", "24381616").param("coverImgId", image_id);
let response = client.playlist_cover_update(&query).await?;
```

### 上传图片并更新歌单封面

**方法名 :** `playlist_cover_update_with_image`

**签名 :** `pub async fn playlist_cover_update_with_image(&self, query: &Query, image_name: &str, image_data: Vec<u8>, image_mimetype: Option<&str>) -> Result<ApiResponse>`

**必选参数 :** `id`

`id` 为歌单 ID。传图片文件名、完整字节和 MIME 类型。先上传图片再更新封面，`body.data` 包含更新回包以及 `imgId`、`url_pre`。

示例输入：`image_bytes` 为 `Vec<u8>`。

```rust
let query = Query::new().param("id", "24381616");
let response = client
    .playlist_cover_update_with_image(&query, "cover.jpg", image_bytes, Some("image/jpeg"))
    .await?;
let cover_id = &response.body["data"]["imgId"];
```

### 获取歌单详情

**方法名 :** `playlist_detail`

**必选参数 :** `id`

**可选参数 :** `s=8`

`s` 指最近收藏者数量。`body.playlist.tracks` 可能只有部分歌曲；连续分页请从 `body.playlist.trackIds` 建立 `PlaylistSnapshot`。

```rust
let query = Query::new().param("id", "24381616");
let response = client.playlist_detail(&query).await?;
```

### 独立读取一页歌单歌曲

**方法名 :** `playlist_track_all`

**必选参数 :** `id`

**可选参数 :** `limit=1000`、`offset=0`、`s=8`

每次先取歌单详情，再按 ID 范围取歌曲详情；`offset` 从 `0` 开始。`limit` 省略或为 `0` 时取 **1000**，不是自动取完整歌单。负数、非整数或超出 `usize` 的参数在请求前返回 `InvalidParam`。越过末尾时返回 `songs: []`、`privileges: []`，不请求空 ID 列表。歌单详情业务失败时保留失败响应的正文和 Cookie，不伪装成空歌单。

```rust
let query = Query::new().param("id", "24381616").param("limit", "10").param("offset", "0");
let response = client.playlist_track_all(&query).await?;
response.require_success()?;
let songs = &response.body["songs"];
```

### 用歌单快照连续取页

**方法名 :** `playlist_tracks_page`

**签名 :** `pub async fn playlist_tracks_page(&self, snapshot: &PlaylistSnapshot, offset: usize, limit: usize, query: &Query) -> Result<ApiResponse>`

无需额外的 `Query` 业务参数。

`cria::PlaylistSnapshot::from_detail(response: &ApiResponse) -> cria::error::Result<Self>` 要求歌单详情明确成功且有 `playlist.trackIds` 数组；每个条目的 `id` 必须是正整数或可解析的十进制正整数字符串。缺失数组或 ID 无效时报错，不能用可能截断的 `tracks` 替代。`len(&self) -> usize` 返回 ID 数量，`is_empty(&self) -> bool` 判断是否为空。

快照只保存本次打开的有序 ID，克隆共享同一列表；刷新歌单时重新构建。分页显式传 `offset` 和 `limit`，不从 `query` 读取这两个值。`limit=0` 返回 `InvalidParam`，越界为空页。`query` 仅提供通用请求选项。每个非空页仅请求一次 eapi 歌曲详情，读取 `body.songs` 与 `body.privileges`。

```rust
let query = Query::new().param("id", "24381616");
let detail = client.playlist_detail(&query).await?;
let snapshot = cria::PlaylistSnapshot::from_detail(&detail)?;
let response = client.playlist_tracks_page(&snapshot, 0, 100, &query).await?;
response.require_success()?;
if snapshot.len() > 100 {
    let next = client.playlist_tracks_page(&snapshot, 100, 100, &query).await?;
    next.require_success()?;
}
```

### 歌单详情动态

**方法名 :** `playlist_detail_dynamic`

**必选参数 :** `id`

**可选参数 :** `s=8`

返回评论数、播放数、收藏状态等动态信息，不用于构建歌曲快照。

```rust
let query = Query::new().param("id", "24381616");
let response = client.playlist_detail_dynamic(&query).await?;
```

### 相关歌单推荐

**方法名 :** `playlist_detail_rcmd_get`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "8039587836");
let response = client.playlist_detail_rcmd_get(&query).await?;
```

### 精品歌单标签列表

**方法名 :** `playlist_highquality_tags`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.playlist_highquality_tags(&query).await?;
```

### 热门歌单分类

**方法名 :** `playlist_hot`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.playlist_hot(&query).await?;
```

### 通过元数据、链接或文字创建导入任务

**方法名 :** `playlist_import_name_task_create`

**必选参数 :** `local` 或 `link` 或 `text`

**可选参数 :** `importStarPlaylist=false`、`playlistName`

按 `local` → `link` → `text` 的顺序选择一种来源。`local`、`link` 的空字符串视为未提供；一旦选中，格式错误不回退到其他来源。没有有效来源、JSON 结构或条目不合要求时在请求前返回 `InvalidParam`。

- `local`：非空 JSON 对象数组，如 `[{"name":"海阔天空","artist":"Beyond"}]`。每项的 `name` 必须是非空白字符串；可选的 `artist` 和 `album` 必须为字符串。
- `link`：非空 JSON 字符串数组，如 `["https://music.163.com/playlist?id=24381616"]`。每项必须是有协议与主机名的绝对链接。在编码前校验非空主机名，支持方括号包围的 IPv6 地址。
- `text`：非空白歌曲文本。`link` 和 `text` 由客户端按 `encodeURI` 规则编码；仅这两种方式使用 `playlistName`，省略或全为空白时按本地时间生成 `导入音乐 YYYY/M/D HH:mm:ss`。

`importStarPlaylist=true` 或 `1` 表示导入「我喜欢的音乐」，`false`、`0`、缺省或无法识别的值均为否。

```rust
let query = Query::new().param("text", "海阔天空 Beyond").param("playlistName", "通勤音乐");
let response = client.playlist_import_name_task_create(&query).await?;
```

### 歌单导入 - 任务状态

**方法名 :** `playlist_import_task_status`

**必选参数 :** `id`

`id` 是创建导入任务后返回的任务 ID，不是歌单 ID。

```rust
let query = Query::new().param("id", "123834369");
let response = client.playlist_import_task_status(&query).await?;
```

### 获取点赞过的视频

**方法名 :** `playlist_mylike`

**可选参数 :** `time=-1`、`limit=12`

```rust
let query = Query::new();
let response = client.playlist_mylike(&query).await?;
```

### 调整歌单顺序

**方法名 :** `playlist_order_update`

**必选参数 :** `ids`

按显示顺序提供歌单 ID 的 JSON 数组字符串。

```rust
let query = Query::new().param("ids", "[24381616,3143833470]");
let response = client.playlist_order_update(&query).await?;
```

### 公开隐私歌单

**方法名 :** `playlist_privacy`

**必选参数 :** `id`

将隐私歌单设为公开（固定 `privacy=0`）。

```rust
let query = Query::new().param("id", "12345678");
let response = client.playlist_privacy(&query).await?;
```

### 收藏/取消收藏歌单

**方法名 :** `playlist_subscribe`

**必选参数 :** `t`、`id`

`t=1` 收藏；`t=0` 或 `t=2` 取消。缺少或传入其他值会在请求前返回 `InvalidParam`。

```rust
let query = Query::new().param("t", "1").param("id", "106697785");
let response = client.playlist_subscribe(&query).await?;
```

### 歌单收藏者

**方法名 :** `playlist_subscribers`

**必选参数 :** `id`

**可选参数 :** `limit=20`、`offset=0`

```rust
let query = Query::new().param("id", "544215255").param("limit", "30");
let response = client.playlist_subscribers(&query).await?;
```

### 收藏视频到视频歌单

**方法名 :** `playlist_track_add`

**必选参数 :** `pid`、`ids`

添加视频用 `pid` 指定视频歌单，`ids` 为逗号分隔的视频 ID。

```rust
let query = Query::new().param("pid", "5271999357").param("ids", "186041");
let response = client.playlist_track_add(&query).await?;
```

### 从视频歌单移除视频

**方法名 :** `playlist_track_delete`

**必选参数 :** `id`、`ids`

移除视频用 `id` 指定视频歌单（不是 `pid`），`ids` 为逗号分隔的视频 ID。

```rust
let query = Query::new().param("id", "5271999357").param("ids", "186041");
let response = client.playlist_track_delete(&query).await?;
```

### 向歌单添加歌曲或从中删除歌曲

**方法名 :** `playlist_tracks`

**必选参数 :** `op`、`pid`、`tracks`

`pid` 为歌单 ID，`tracks` 为逗号分隔的歌曲 ID。`op` 只能是 `add`（添加）或 `del`（删除）；省略、空串或其他值在请求前返回 `InvalidParam`。

```rust
let query = Query::new()
    .param("pid", "24381616")
    .param("tracks", "347231,347230")
    .param("op", "add");
let response = client.playlist_tracks(&query).await?;
```

### 歌单更新播放量

**方法名 :** `playlist_update_playcount`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "24381616");
let response = client.playlist_update_playcount(&query).await?;
```

### 最近播放的视频

**方法名 :** `playlist_video_recent`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.playlist_video_recent(&query).await?;
```

### 获取用户歌单

**方法名 :** `user_playlist`

**必选参数 :** `uid`

**可选参数 :** `limit=30`、`offset=0`

```rust
let query = Query::new().param("uid", "32953014");
let response = client.user_playlist(&query).await?;
```

### 相关歌单

**方法名 :** `related_playlist`

**必选参数 :** `id`

根据歌单网页解析推荐列表，见 `body.playlists`。不通过网关查询；列表为空也可能是页面结构已改变。

```rust
let query = Query::new().param("id", "1");
let response = client.related_playlist(&query).await?;
```

## 评论与点赞

资源 `type`：`0` 歌曲、`1` MV、`2` 歌单、`3` 专辑、`4` 电台节目、`5` 视频、`6` 动态、`7` 电台。`comment`、`comment_like` 和 `resource_like` 省略类型时按歌曲处理，显式给出未知类型会返回 `InvalidParam`。这三种操作在 `type=6` 时必须传完整的 `threadId`，而不是 `id`。独立的发送、删除和回复方法则始终要求 `type` 与 `id`。

评论列表中 `before` 通常取上一页最后一条评论的 `time`；楼层与新版评论使用各自的分页参数。

### 发送、删除或回复评论

**方法名 :** `comment`

**必选参数 :** `t`、`id` 或 `threadId`

**可选参数 :** `commentId`、`content`、`type=0`

`t=1` 发送（传 `content`），`t=0` 删除（传 `commentId`），`t=2` 回复（同时传 `commentId` 和 `content`）。动态传 `type=6` 与完整 `threadId`，其他资源传 `id`。本方法使用 `commentId`，而不是独立接口的 `cid`。

```rust
let query = Query::new()
    .param("t", "1")
    .param("type", "0")
    .param("id", "186016")
    .param("content", "很好听");
let response = client.comment(&query).await?;
```

### 发送评论

**方法名 :** `comment_add`

**必选参数 :** `type`、`id`、`content`

显式提供 `type` 和 `id`，由客户端拼接线程前缀。即使是动态也传 `id`，不接受完整 `threadId` 替代。

```rust
let query = Query::new().param("type", "0").param("id", "186016").param("content", "谢谢分享");
let response = client.comment_add(&query).await?;
```

### 专辑评论

**方法名 :** `comment_album`

**必选参数 :** `id`

**可选参数 :** `limit=20`、`offset=0`、`before=0`

`id` 是对应资源的 ID；翻页时可将上页末条评论的 `time` 传给 `before`。

```rust
let query = Query::new().param("id", "32311");
let response = client.comment_album(&query).await?;
```

### 评论默认文案

**方法名 :** `comment_default_text`

**必选参数 :** `threadId`

`threadId` 是完整评论线程 ID，例如歌曲 `R_SO_4_186016`。

```rust
let query = Query::new().param("threadId", "R_SO_4_186016");
let response = client.comment_default_text(&query).await?;
```

### 删除评论

**方法名 :** `comment_delete`

**必选参数 :** `type`、`id`、`cid`

显式提供 `type` 和 `id`，由客户端拼接线程前缀。即使是动态也传 `id`，不接受完整 `threadId` 替代。

示例输入：`comment_id` 为 `&str`。

```rust
let query = Query::new().param("type", "0").param("id", "186016").param("cid", comment_id);
let response = client.comment_delete(&query).await?;
```

### 电台节目评论

**方法名 :** `comment_dj`

**必选参数 :** `id`

**可选参数 :** `limit=20`、`offset=0`、`before=0`

`id` 是对应资源的 ID；翻页时可将上页末条评论的 `time` 传给 `before`。

```rust
let query = Query::new().param("id", "794062371");
let response = client.comment_dj(&query).await?;
```

### 获取动态评论

**方法名 :** `comment_event`

**必选参数 :** `threadId`

**可选参数 :** `limit=20`、`offset=0`、`before=0`

从动态数据中获取完整 `threadId`，不要只传动态数字 ID。

```rust
let query = Query::new().param("threadId", "A_EV_2_6559519868_32953014");
let response = client.comment_event(&query).await?;
```

### 楼层评论

**方法名 :** `comment_floor`

**必选参数 :** `id`、`parentCommentId`

**可选参数 :** `time=-1`、`limit=20`、`type=0`

`parentCommentId` 为父评论 ID；下一页 `time` 可用上页末条的时间。

```rust
let query = Query::new()
    .param("parentCommentId", "1438569889")
    .param("id", "29764564")
    .param("type", "0");
let response = client.comment_floor(&query).await?;
```

### 热门评论

**方法名 :** `comment_hot`

**必选参数 :** `id`

**可选参数 :** `limit=20`、`offset=0`、`before=0`、`type=0`

```rust
let query = Query::new().param("id", "186016").param("type", "0");
let response = client.comment_hot(&query).await?;
```

### 热评墙广场信息

**方法名 :** `comment_hotwall_square_info`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.comment_hotwall_square_info(&query).await?;
```

### 评论抱一抱列表

**方法名 :** `comment_hug_list`

**必选参数 :** `uid`、`cid`、`sid`

**可选参数 :** `cursor=-1`、`page=1`、`idCursor=-1`、`pageSize=100`、`type=0`

`sid` 是资源 ID，`uid` 是目标用户 ID，`cid` 是评论 ID。通过 `type` 选择线程前缀。

```rust
let query = Query::new()
    .param("uid", "285516405")
    .param("cid", "1167145843")
    .param("sid", "863481066")
    .param("pageSize", "2")
    .param("page", "1");
let response = client.comment_hug_list(&query).await?;
```

### 评论统计数据

**方法名 :** `comment_info_list`

**必选参数 :** `ids`

**可选参数 :** `type=0`

`ids` 是逗号分隔的资源 ID 列表，单项也用 `ids`，不会回退到 `id`。

```rust
let query = Query::new().param("type", "0").param("ids", "186016,347230");
let response = client.comment_info_list(&query).await?;
```

### 点赞或取消点赞评论

**方法名 :** `comment_like`

**必选参数 :** `id` 或 `threadId`、`cid`、`t`

**可选参数 :** `type=0`

`t=1` 点赞，`t=0` 取消，`cid` 是评论 ID。`type=6` 要求完整、非空白的 `threadId`，按原值发送，不再拼接前缀；其他类型用 `id`。

```rust
let query = Query::new()
    .param("type", "6")
    .param("threadId", "A_EV_2_6559519868_32953014")
    .param("cid", "12840183")
    .param("t", "1");
let response = client.comment_like(&query).await?;
```

### 歌曲评论

**方法名 :** `comment_music`

**必选参数 :** `id`

**可选参数 :** `limit=20`、`offset=0`、`before=0`

`id` 是对应资源的 ID；翻页时可将上页末条评论的 `time` 传给 `before`。

```rust
let query = Query::new().param("id", "186016").param("limit", "1");
let response = client.comment_music(&query).await?;
```

### MV 评论

**方法名 :** `comment_mv`

**必选参数 :** `id`

**可选参数 :** `limit=20`、`offset=0`、`before=0`

`id` 是对应资源的 ID；翻页时可将上页末条评论的 `time` 传给 `before`。

```rust
let query = Query::new().param("id", "5436712");
let response = client.comment_mv(&query).await?;
```

### 新版评论接口

**方法名 :** `comment_new`

**必选参数 :** `id`

**可选参数 :** `sortType=99`、`pageNo=1`、`pageSize=20`、`cursor=0`、`showInner=true`、`type=0`

`sortType=1` 或 `99` 为推荐排序，`2` 为热度排序，这两类根据页码与每页条数计算游标。按时间排序（`3`）时传入上页游标。

```rust
let query = Query::new().param("type", "0").param("id", "1407551413").param("sortType", "3");
let response = client.comment_new(&query).await?;
```

### 歌单评论

**方法名 :** `comment_playlist`

**必选参数 :** `id`

**可选参数 :** `limit=20`、`offset=0`、`before=0`

`id` 是对应资源的 ID；翻页时可将上页末条评论的 `time` 传给 `before`。

```rust
let query = Query::new().param("id", "705123491");
let response = client.comment_playlist(&query).await?;
```

### 回复评论

**方法名 :** `comment_reply`

**必选参数 :** `type`、`id`、`cid`、`content`

显式提供 `type` 和 `id`，由客户端拼接线程前缀。即使是动态也传 `id`，不接受完整 `threadId` 替代。

示例输入：`comment_id` 为 `&str`。

```rust
let query = Query::new()
    .param("type", "0")
    .param("id", "186016")
    .param("content", "谢谢分享")
    .param("cid", comment_id);
let response = client.comment_reply(&query).await?;
```

### 举报评论

**方法名 :** `comment_report`

**必选参数 :** `id`、`cid`、`reason`

`id` 是歌曲 ID，`cid` 是该歌曲下的评论 ID，`reason` 为举报理由。只适用于歌曲评论。

示例输入：`comment_id`、`report_reason` 为 `&str`。

```rust
let query = Query::new()
    .param("id", "186016")
    .param("cid", comment_id)
    .param("reason", report_reason);
let response = client.comment_report(&query).await?;
```

### 视频评论

**方法名 :** `comment_video`

**必选参数 :** `id`

**可选参数 :** `limit=20`、`offset=0`、`before=0`

`id` 是对应资源的 ID；翻页时可将上页末条评论的 `time` 传给 `before`。

```rust
let query = Query::new().param("id", "89ADDE33C0AAE8EC14B99F6750DB954D");
let response = client.comment_video(&query).await?;
```

### 抱一抱评论

**方法名 :** `hug_comment`

**必选参数 :** `uid`、`cid`、`sid`

**可选参数 :** `type=0`

`sid` 是资源 ID，`uid` 是目标用户 ID，`cid` 是评论 ID。通过 `type` 选择线程前缀。

```rust
let query = Query::new()
    .param("uid", "285516405")
    .param("cid", "1167145843")
    .param("sid", "863481066");
let response = client.hug_comment(&query).await?;
```

### 点赞或取消点赞资源

**方法名 :** `resource_like`

**必选参数 :** `id` 或 `threadId`、`t`

**可选参数 :** `type=0`

`t=1` 点赞，`t=0` 取消。`type=6` 传完整、非空白的动态 `threadId`，其他类型传 `id`。操作参数与线程规则同 `comment_like`。

```rust
let query = Query::new().param("t", "1").param("type", "1").param("id", "5436712");
let response = client.resource_like(&query).await?;
```

## 歌手

### 获取歌手专辑

**方法名 :** `artist_album`

**必选参数 :** `id`

**可选参数 :** `limit=30`、`offset=0`

```rust
let query = Query::new().param("id", "6452").param("limit", "5");
let response = client.artist_album(&query).await?;
```

### 获取歌手描述

**方法名 :** `artist_desc`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "6452");
let response = client.artist_desc(&query).await?;
```

### 获取歌手详情

**方法名 :** `artist_detail`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "11972054");
let response = client.artist_detail(&query).await?;
```

### 歌手详情动态

**方法名 :** `artist_detail_dynamic`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "15396");
let response = client.artist_detail_dynamic(&query).await?;
```

### 歌手粉丝

**方法名 :** `artist_fans`

**必选参数 :** `id`

**可选参数 :** `limit=20`、`offset=0`

```rust
let query = Query::new().param("id", "2116").param("limit", "10").param("offset", "0");
let response = client.artist_fans(&query).await?;
```

### 歌手粉丝数量

**方法名 :** `artist_follow_count`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "2116");
let response = client.artist_follow_count(&query).await?;
```

### 歌手分类列表

**方法名 :** `artist_list`

**可选参数 :** `initial`、`offset=0`、`limit=30`、`type=1`、`area`

`initial` 可传首字母、`-1`（热门）或 `0`（其他）。`type`：`-1` 全部、`1` 男歌手、`2` 女歌手、`3` 乐队。`area`：`-1` 全部、`7` 华语、`96` 欧美、`8` 日本、`16` 韩国、`0` 其他。

```rust
let query = Query::new().param("type", "1").param("area", "96").param("initial", "b");
let response = client.artist_list(&query).await?;
```

### 歌手的 MV

**方法名 :** `artist_mv`

**必选参数 :** `id`

**可选参数 :** `limit=30`、`offset=0`

```rust
let query = Query::new().param("id", "6452");
let response = client.artist_mv(&query).await?;
```

### 关注歌手新 MV

**方法名 :** `artist_new_mv`

**可选参数 :** `limit=20`、`before=当前毫秒时间戳`

下一页的 `before` 可取上一页末项的 `publishTime`。

```rust
let query = Query::new().param("limit", "1");
let response = client.artist_new_mv(&query).await?;
```

### 关注歌手新歌

**方法名 :** `artist_new_song`

**可选参数 :** `limit=20`、`before=当前毫秒时间戳`

下一页的 `before` 可取上一页末项的 `publishTime`。

```rust
let query = Query::new().param("limit", "1");
let response = client.artist_new_song(&query).await?;
```

### 获取关注歌手的新歌曲和 MV

**方法名 :** `artist_new_song_mv_list_v2`

**可选参数 :** `startTimestamp`、`before`、`sourceType=1`、`limit=10`、`firstRequest=true`

起始毫秒时间戳优先取 `startTimestamp`，再取 `before`，都没有时用当前时间。

```rust
let query = Query::new().param("limit", "10");
let response = client.artist_new_song_mv_list_v2(&query).await?;
```

### 获取所有关注歌手最近的 50 首新歌

**方法名 :** `artist_new_song_playall`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.artist_new_song_playall(&query).await?;
```

### 分页查询歌手歌曲

**方法名 :** `artist_songs`

**必选参数 :** `id`

**可选参数 :** `order=hot`、`offset=0`、`limit=100`

`order=hot` 按热门排序，`time` 按时间排序。

```rust
let query = Query::new().param("id", "6452");
let response = client.artist_songs(&query).await?;
```

### 收藏/取消收藏歌手

**方法名 :** `artist_sub`

**必选参数 :** `id`、`t`

`t=1` 收藏或订阅，`t=0` 取消。缺失、空串或其他值在请求前返回 `InvalidParam`。

```rust
let query = Query::new().param("id", "6452").param("t", "1");
let response = client.artist_sub(&query).await?;
```

### 收藏的歌手列表

**方法名 :** `artist_sublist`

**可选参数 :** `limit=25`、`offset=0`

```rust
let query = Query::new();
let response = client.artist_sublist(&query).await?;
```

### 歌手热门 50 首歌曲

**方法名 :** `artist_top_song`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "6452");
let response = client.artist_top_song(&query).await?;
```

### 获取歌手视频

**方法名 :** `artist_video`

**必选参数 :** `id`

**可选参数 :** `size=10`、`cursor=0`、`order=0`

`order=0` 按时间，`1` 按热度；下一页传上次返回的 `cursor`。

```rust
let query = Query::new().param("id", "2116");
let response = client.artist_video(&query).await?;
```

### 歌手信息与热门单曲

**方法名 :** `artists`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "6452");
let response = client.artists(&query).await?;
```

## 专辑与数字专辑

### 获取专辑内容

**方法名 :** `album`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "32311");
let response = client.album(&query).await?;
```

### 数字专辑产品详情

**方法名 :** `album_detail`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "84547195");
let response = client.album_detail(&query).await?;
```

### 专辑动态信息

**方法名 :** `album_detail_dynamic`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "32311");
let response = client.album_detail_dynamic(&query).await?;
```

### 数字专辑-新碟上架

**方法名 :** `album_list`

**可选参数 :** `limit=30`、`offset=0`、`area=ALL`、`type`

```rust
let query = Query::new().param("limit", "10");
let response = client.album_list(&query).await?;
```

### 数字专辑-语种风格馆

**方法名 :** `album_list_style`

**可选参数 :** `limit=10`、`offset=0`、`area=Z_H`

地区编码：`Z_H` 华语、`E_A` 欧美、`KR` 韩国、`JP` 日本。

```rust
let query = Query::new().param("area", "Z_H").param("offset", "2");
let response = client.album_list_style(&query).await?;
```

### 全部新碟

**方法名 :** `album_new`

**可选参数 :** `limit=30`、`offset=0`、`area=ALL`

地区编码：`ALL` 全部、`ZH` 华语、`EA` 欧美、`KR` 韩国、`JP` 日本。

```rust
let query = Query::new().param("area", "KR").param("limit", "10");
let response = client.album_new(&query).await?;
```

### 最新专辑

**方法名 :** `album_newest`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.album_newest(&query).await?;
```

### 获取专辑歌曲的音质

**方法名 :** `album_privilege`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "168223858");
let response = client.album_privilege(&query).await?;
```

### 数字专辑与单曲销量榜

**方法名 :** `album_songsaleboard`

**可选参数 :** `albumType=0`、`type=daily`、`year`

`albumType=0` 为数字专辑、`1` 为数字单曲。`type` 支持 `daily`、`week`、`year`、`total`；当 `type=year` 时传入 `year`。

```rust
let query = Query::new().param("type", "year").param("year", "2020").param("albumType", "0");
let response = client.album_songsaleboard(&query).await?;
```

### 收藏/取消收藏专辑

**方法名 :** `album_sub`

**必选参数 :** `id`、`t`

`t=1` 收藏或订阅，`t=0` 取消。缺失、空串或其他值在请求前返回 `InvalidParam`。

```rust
let query = Query::new().param("id", "32311").param("t", "1");
let response = client.album_sub(&query).await?;
```

### 获取已收藏专辑列表

**方法名 :** `album_sublist`

**可选参数 :** `limit=25`、`offset=0`

```rust
let query = Query::new();
let response = client.album_sublist(&query).await?;
```

### 数字专辑详情

**方法名 :** `digital_album_detail`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "120605500");
let response = client.digital_album_detail(&query).await?;
```

### 购买数字专辑

**方法名 :** `digital_album_ordering`

**必选参数 :** `payment`、`id`

**可选参数 :** `quantity=1`

`payment` 指支付方式，`id` 为数字专辑 ID。此调用会发起订单，请仅在用户确认后提交。

示例输入：`payment_method` 为 `&str`。

```rust
let query = Query::new()
    .param("id", "86286082")
    .param("payment", payment_method)
    .param("quantity", "1");
let response = client.digital_album_ordering(&query).await?;
```

### 我的数字专辑

**方法名 :** `digital_album_purchased`

**可选参数 :** `limit=30`、`offset=0`

```rust
let query = Query::new().param("limit", "10");
let response = client.digital_album_purchased(&query).await?;
```

### 数字专辑销量

**方法名 :** `digital_album_sales`

**必选参数 :** `ids`

`ids` 为数字专辑 ID，多个用逗号分隔。

```rust
let query = Query::new().param("ids", "120605500,125080528");
let response = client.digital_album_sales(&query).await?;
```

## MV 与视频

### 全部 MV

**方法名 :** `mv_all`

**可选参数 :** `area=全部`、`type=全部`、`order=上升最快`、`offset=0`、`limit=30`

`area` 可传 `内地`、`港台`、`欧美`、`日本`、`韩国` 或 `全部`；`type` 如 `官方版`、`现场版`、`网易出品`；`order` 可传 `上升最快`、`最热` 或 `最新`。

```rust
let query = Query::new().param("area", "港台");
let response = client.mv_all(&query).await?;
```

### MV 详情

**方法名 :** `mv_detail`

**必选参数 :** `mvid`

`mvid` 为 MV ID。需要播放链接时将同一 ID 传给 `mv_url` 的 `id`。

```rust
let query = Query::new().param("mvid", "5436712");
let response = client.mv_detail(&query).await?;
```

### MV 点赞、转发与评论计数

**方法名 :** `mv_detail_info`

**必选参数 :** `mvid`

```rust
let query = Query::new().param("mvid", "5436712");
let response = client.mv_detail_info(&query).await?;
```

### 网易出品 MV

**方法名 :** `mv_exclusive_rcmd`

**可选参数 :** `offset=0`、`limit=30`

```rust
let query = Query::new().param("limit", "10");
let response = client.mv_exclusive_rcmd(&query).await?;
```

### 最新 MV

**方法名 :** `mv_first`

**可选参数 :** `area`、`limit=30`

```rust
let query = Query::new().param("limit", "10");
let response = client.mv_first(&query).await?;
```

### 收藏/取消收藏 MV

**方法名 :** `mv_sub`

**必选参数 :** `mvid`、`t`

`t=1` 收藏或订阅，`t=0` 取消。缺失、空串或其他值在请求前返回 `InvalidParam`。

```rust
let query = Query::new().param("mvid", "5436712").param("t", "1");
let response = client.mv_sub(&query).await?;
```

### 收藏的 MV 列表

**方法名 :** `mv_sublist`

**可选参数 :** `limit=25`、`offset=0`

```rust
let query = Query::new();
let response = client.mv_sublist(&query).await?;
```

### MV 播放地址

**方法名 :** `mv_url`

**必选参数 :** `id`

**可选参数 :** `r=1080`

`r` 是分辨率，可用值以 `mv_detail` 为准。

```rust
let query = Query::new().param("id", "10896407").param("r", "1080");
let response = client.mv_url(&query).await?;
```

### 获取视频分类列表

**方法名 :** `video_category_list`

**可选参数 :** `offset=0`、`limit=99`

```rust
let query = Query::new();
let response = client.video_category_list(&query).await?;
```

### 视频详情

**方法名 :** `video_detail`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "89ADDE33C0AAE8EC14B99F6750DB954D");
let response = client.video_detail(&query).await?;
```

### 获取视频点赞转发评论数数据

**方法名 :** `video_detail_info`

**必选参数 :** `vid`

```rust
let query = Query::new().param("vid", "89ADDE33C0AAE8EC14B99F6750DB954D");
let response = client.video_detail_info(&query).await?;
```

### 获取视频标签/分类下的视频

**方法名 :** `video_group`

**必选参数 :** `id`

**可选参数 :** `offset=0`

```rust
let query = Query::new().param("id", "9104");
let response = client.video_group(&query).await?;
```

### 获取视频标签列表

**方法名 :** `video_group_list`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.video_group_list(&query).await?;
```

### 收藏或取消收藏视频

**方法名 :** `video_sub`

**必选参数 :** `id`、`t`

`t=1` 收藏或订阅，`t=0` 取消。缺失、空串或其他值在请求前返回 `InvalidParam`。

```rust
let query = Query::new().param("id", "89ADDE33C0AAE8EC14B99F6750DB954D").param("t", "1");
let response = client.video_sub(&query).await?;
```

### 获取全部视频列表

**方法名 :** `video_timeline_all`

**可选参数 :** `offset=0`

```rust
let query = Query::new();
let response = client.video_timeline_all(&query).await?;
```

### 获取推荐视频

**方法名 :** `video_timeline_recommend`

**可选参数 :** `offset=0`

```rust
let query = Query::new().param("offset", "10");
let response = client.video_timeline_recommend(&query).await?;
```

### 获取视频播放地址

**方法名 :** `video_url`

**必选参数 :** `id`

**可选参数 :** `res=1080`

```rust
let query = Query::new().param("id", "89ADDE33C0AAE8EC14B99F6750DB954D");
let response = client.video_url(&query).await?;
```

### 相关视频

**方法名 :** `related_allvideo`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "89ADDE33C0AAE8EC14B99F6750DB954D");
let response = client.related_allvideo(&query).await?;
```

### 歌曲相关视频

**方法名 :** `mlog_music_rcmd`

**必选参数 :** `songid`

**可选参数 :** `mvid=0`、`limit=10`

`songid` 为歌曲 ID；可用 `mvid` 指定优先推荐的 MV。

```rust
let query = Query::new().param("songid", "186016");
let response = client.mlog_music_rcmd(&query).await?;
```

### 按时间查询收藏的 Mlog

**方法名 :** `mlog_mycollect`

**可选参数 :** `time=-1`、`limit=30`、`type=3`

```rust
let query = Query::new().param("limit", "10");
let response = client.mlog_mycollect(&query).await?;
```

### 将 mlog id 转为视频 id

**方法名 :** `mlog_to_video`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "a1qOVPTWKS1ZrK8");
let response = client.mlog_to_video(&query).await?;
```

### 获取 mlog 播放地址

**方法名 :** `mlog_url`

**必选参数 :** `id`

**可选参数 :** `res=1080`

```rust
let query = Query::new().param("id", "a1qOVPTWKS1ZrK8");
let response = client.mlog_url(&query).await?;
```

## 电台与节目

### 电台横幅

**方法名 :** `dj_banner`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.dj_banner(&query).await?;
```

### 电台非热门类型

**方法名 :** `dj_category_excludehot`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.dj_category_excludehot(&query).await?;
```

### 播客分类列表（新版）

**方法名 :** `dj_category_list`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.dj_category_list(&query).await?;
```

### 电台推荐类型

**方法名 :** `dj_category_recommend`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.dj_category_recommend(&query).await?;
```

### 电台分类

**方法名 :** `dj_catelist`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.dj_catelist(&query).await?;
```

### 电台详情

**方法名 :** `dj_detail`

**必选参数 :** `rid`

```rust
let query = Query::new().param("rid", "336355127");
let response = client.dj_detail(&query).await?;
```

### DIFM 电台 - 分类

**方法名 :** `dj_difm_all_style_channel`

**可选参数 :** `sources=[0]`

`sources` 传 JSON 数组字符串。

```rust
let query = Query::new().param("sources", "[0]");
let response = client.dj_difm_all_style_channel(&query).await?;
```

### DIFM 电台 - 收藏频道

**方法名 :** `dj_difm_channel_subscribe`

**必选参数 :** `id`

示例输入：`channel_id` 为 `&str`。

```rust
let query = Query::new().param("id", channel_id);
let response = client.dj_difm_channel_subscribe(&query).await?;
```

### DIFM 电台 - 取消收藏频道

**方法名 :** `dj_difm_channel_unsubscribe`

**必选参数 :** `id`

示例输入：`channel_id` 为 `&str`。

```rust
let query = Query::new().param("id", channel_id);
let response = client.dj_difm_channel_unsubscribe(&query).await?;
```

### DIFM 电台 - 播放列表

**方法名 :** `dj_difm_playing_tracks_list`

**必选参数 :** `channelId`

**可选参数 :** `limit=5`、`source=0`

示例输入：`channel_id` 为 `&str`。

```rust
let query = Query::new().param("channelId", channel_id);
let response = client.dj_difm_playing_tracks_list(&query).await?;
```

### DIFM 电台 - 收藏列表

**方法名 :** `dj_difm_subscribe_channels_get`

**可选参数 :** `sources=[0]`

`sources` 传 JSON 数组字符串。

```rust
let query = Query::new().param("sources", "[0]");
let response = client.dj_difm_subscribe_channels_get(&query).await?;
```

### 热门电台

**方法名 :** `dj_hot`

**可选参数 :** `limit=30`、`offset=0`

```rust
let query = Query::new();
let response = client.dj_hot(&query).await?;
```

### 付费精选

**方法名 :** `dj_paygift`

**可选参数 :** `limit=30`、`offset=0`

```rust
let query = Query::new().param("limit", "10").param("offset", "20");
let response = client.dj_paygift(&query).await?;
```

### 电台个性推荐

**方法名 :** `dj_personalize_recommend`

**可选参数 :** `limit=6`

```rust
let query = Query::new().param("limit", "5");
let response = client.dj_personalize_recommend(&query).await?;
```

### 电台节目

**方法名 :** `dj_program`

**必选参数 :** `rid`

**可选参数 :** `asc=false`、`limit=30`、`offset=0`

`rid` 为电台 ID。`asc=true` 或 `1` 按升序，`asc=false` 或 `0` 按降序；省略为降序，其他值（含空串）在请求前返回 `InvalidParam`。

```rust
let query = Query::new().param("rid", "336355127").param("asc", "1").param("limit", "40");
let response = client.dj_program(&query).await?;
```

### 电台节目详情

**方法名 :** `dj_program_detail`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "1367665101");
let response = client.dj_program_detail(&query).await?;
```

### 电台节目榜

**方法名 :** `dj_program_toplist`

**可选参数 :** `limit=100`、`offset=0`

```rust
let query = Query::new().param("limit", "1");
let response = client.dj_program_toplist(&query).await?;
```

### 24 小时节目榜

**方法名 :** `dj_program_toplist_hours`

**可选参数 :** `limit=100`

```rust
let query = Query::new().param("limit", "1");
let response = client.dj_program_toplist_hours(&query).await?;
```

### 类别热门电台

**方法名 :** `dj_radio_hot`

**必选参数 :** `cateId`

**可选参数 :** `limit=30`、`offset=0`

```rust
let query = Query::new().param("cateId", "2001");
let response = client.dj_radio_hot(&query).await?;
```

### 电台排行榜

**方法名 :** `dj_radio_top`

**必选参数 :** `djRadioId`

**可选参数 :** `sortIndex=1`、`dataGapDays=7`、`dataType=3`

`sortIndex`：`1` 播放、`2` 点赞、`3` 评论、`4` 分享、`5` 收藏。`dataGapDays` 为统计天数。

```rust
let query = Query::new()
    .param("djRadioId", "336355127")
    .param("sortIndex", "1")
    .param("dataGapDays", "7");
let response = client.dj_radio_top(&query).await?;
```

### 电台推荐

**方法名 :** `dj_recommend`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.dj_recommend(&query).await?;
```

### 电台分类推荐

**方法名 :** `dj_recommend_type`

**必选参数 :** `type`

`type` 为电台分类 ID，见 `dj_catelist`。

```rust
let query = Query::new().param("type", "1");
let response = client.dj_recommend_type(&query).await?;
```

### 订阅或取消订阅电台

**方法名 :** `dj_sub`

**必选参数 :** `rid`、`t`

`t=1` 收藏或订阅，`t=0` 取消。缺失、空串或其他值在请求前返回 `InvalidParam`。

```rust
let query = Query::new().param("rid", "336355127").param("t", "0");
let response = client.dj_sub(&query).await?;
```

### 电台订阅列表

**方法名 :** `dj_sublist`

**可选参数 :** `limit=30`、`offset=0`

```rust
let query = Query::new();
let response = client.dj_sublist(&query).await?;
```

### 电台订阅者列表

**方法名 :** `dj_subscriber`

**必选参数 :** `id`

**可选参数 :** `time=-1`、`limit=20`

```rust
let query = Query::new().param("id", "335425050").param("time", "1602761825390");
let response = client.dj_subscriber(&query).await?;
```

### 电台今日优选

**方法名 :** `dj_today_perfered`

**可选参数 :** `page=0`

```rust
let query = Query::new();
let response = client.dj_today_perfered(&query).await?;
```

### 新晋电台榜/热门电台榜

**方法名 :** `dj_toplist`

**可选参数 :** `type=new`、`limit=100`、`offset=0`

`type=hot` 为热门榜，其他值为新晋榜。

```rust
let query = Query::new().param("type", "new").param("limit", "1");
let response = client.dj_toplist(&query).await?;
```

### 24 小时主播榜

**方法名 :** `dj_toplist_hours`

**可选参数 :** `limit=100`

```rust
let query = Query::new().param("limit", "30");
let response = client.dj_toplist_hours(&query).await?;
```

### 主播新人榜

**方法名 :** `dj_toplist_newcomer`

**可选参数 :** `limit=100`、`offset=0`

```rust
let query = Query::new().param("limit", "30");
let response = client.dj_toplist_newcomer(&query).await?;
```

### 付费精品电台

**方法名 :** `dj_toplist_pay`

**可选参数 :** `limit=100`

```rust
let query = Query::new().param("limit", "30");
let response = client.dj_toplist_pay(&query).await?;
```

### 最热主播榜

**方法名 :** `dj_toplist_popular`

**可选参数 :** `limit=100`

```rust
let query = Query::new().param("limit", "30");
let response = client.dj_toplist_popular(&query).await?;
```

### 跑步漫游

**方法名 :** `radio_sport_get`

**可选参数 :** `bpm=50`

```rust
let query = Query::new().param("bpm", "90");
let response = client.radio_sport_get(&query).await?;
```

## 声音与播客

有现成封面 ID 时用 `voice_upload`，有两个文件时用 `voice_upload_with_cover`，只上传封面用 `upload_voice_cover`。两种音频上传都以 `songName` 指定声音名称，省略时从去掉最后一个扩展名的文件名推导。`privacy` 和 `autoPublish` 分别控制私密及自动发布动态，使用 `1` 开启、`0` 关闭。`autoPublishText` 为动态文案，`publishTime` 为发布时间，`orderNo` 为排序号，`composedSongs` 为逗号分隔的关联歌曲 ID。

### 上传声音封面

**方法名 :** `upload_voice_cover`

**签名 :** `pub async fn upload_voice_cover(&self, query: &Query, image_name: &str, image_data: Vec<u8>, image_mimetype: Option<&str>) -> Result<ApiResponse>`

无需额外的 `Query` 业务参数。

只上传图片，返回顶层 `body.imgId` 和 `body.url_pre`。将图片 ID 转成字符串后作为 `voice_upload` 的 `coverImgId`。

示例输入：`image_bytes` 为 `Vec<u8>`。

```rust
let query = Query::new();
let response = client
    .upload_voice_cover(&query, "cover.jpg", image_bytes, Some("image/jpeg"))
    .await?;
let image_id = &response.body["imgId"];
```

### 用已有封面上传声音

**方法名 :** `voice_upload`

**签名 :** `pub async fn voice_upload(&self, query: &Query, file_name: &str, file_data: Vec<u8>, file_mimetype: Option<&str>) -> Result<ApiResponse>`

**必选参数 :** `voiceListId`、`coverImgId`、`categoryId`、`secondCategoryId`、`description`

**可选参数 :** `songName`、`autoPublish=0`、`privacy=0`、`composedSongs`、`autoPublishText`、`publishTime=0`、`orderNo=1`

传入完整音频字节和已上传的封面 ID。`voiceListId` 是播客列表 ID，另传分类、子分类和介绍。音频分块上传完成后先预检查，再提交声音，结果见 `body.data`。 分块大小为 10 MiB；缺少有效上传 ID、分块缺失 ETag、合并或预检查失败时停止。

示例输入：`voice_list_id`、`category_id`、`subcategory_id`、`image_id` 为 `&str`；`audio_bytes` 为 `Vec<u8>`。

```rust
let query = Query::new()
    .param("voiceListId", voice_list_id)
    .param("categoryId", category_id)
    .param("secondCategoryId", subcategory_id)
    .param("description", "清晨的鸟鸣")
    .param("coverImgId", image_id);
let response = client
    .voice_upload(&query, "morning.song.mp3", audio_bytes, Some("audio/mpeg"))
    .await?;
```

### 同时上传声音和封面

**方法名 :** `voice_upload_with_cover`

**签名 :** `pub async fn voice_upload_with_cover(&self, query: &Query, file_name: &str, file_data: Vec<u8>, file_mimetype: Option<&str>, cover_name: &str, cover_data: Vec<u8>, cover_mimetype: Option<&str>) -> Result<ApiResponse>`

**必选参数 :** `voiceListId`、`categoryId`、`secondCategoryId`、`description`

**可选参数 :** `songName`、`autoPublish=0`、`privacy=0`、`composedSongs`、`autoPublishText`、`publishTime=0`、`orderNo=1`

调用时先传音频的文件名、字节和 MIME，再传封面的文件名、字节和 MIME。实际流程先上传封面，再以返回的 ID 上传声音，无须传 `coverImgId`。

示例输入：`voice_list_id`、`category_id`、`subcategory_id` 为 `&str`；`image_bytes`、`audio_bytes` 为 `Vec<u8>`。

```rust
let query = Query::new()
    .param("voiceListId", voice_list_id)
    .param("categoryId", category_id)
    .param("secondCategoryId", subcategory_id)
    .param("description", "清晨的鸟鸣");
let response = client
    .voice_upload_with_cover(
        &query,
        "morning.song.mp3",
        audio_bytes,
        Some("audio/mpeg"),
        "cover.jpg",
        image_bytes,
        Some("image/jpeg"),
    )
    .await?;
```

### 删除声音

**方法名 :** `voice_delete`

**必选参数 :** `ids`

```rust
let query = Query::new().param("ids", "123456");
let response = client.voice_delete(&query).await?;
```

### 播客声音详情

**方法名 :** `voice_detail`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "123456");
let response = client.voice_detail(&query).await?;
```

### 获取声音歌词

**方法名 :** `voice_lyric`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "123456");
let response = client.voice_lyric(&query).await?;
```

### 播客列表详情

**方法名 :** `voicelist_detail`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "123456");
let response = client.voicelist_detail(&query).await?;
```

### 播客声音列表

**方法名 :** `voicelist_list`

**必选参数 :** `voiceListId`

**可选参数 :** `limit=200`、`offset=0`

```rust
let query = Query::new().param("voiceListId", "123456");
let response = client.voicelist_list(&query).await?;
```

### 播客声音搜索

**方法名 :** `voicelist_list_search`

**可选参数 :** `limit=200`、`offset=0`、`name`、`displayStatus`、`type`、`voiceFeeType`、`voiceListId`

`voiceListId` 对应播客列表，`name` 为声音名称；可按展示、类型和付费状态筛选。

```rust
let query = Query::new().param("displayStatus", "ONLINE").param("limit", "20");
let response = client.voicelist_list_search(&query).await?;
```

### 我创建的播客声音

**方法名 :** `voicelist_my_created`

**可选参数 :** `limit=20`

```rust
let query = Query::new().param("limit", "10");
let response = client.voicelist_my_created(&query).await?;
```

### 搜索播客列表

**方法名 :** `voicelist_search`

**可选参数 :** `keyword`、`limit=10`、`offset=30`

使用 `keyword` 搜索。默认 `limit=10`、`offset=30`；从首条开始查询须显式传 `offset=0`。

```rust
let query = Query::new().param("keyword", "古典音乐").param("offset", "0");
let response = client.voicelist_search(&query).await?;
```

### 播客声音排序

**方法名 :** `voicelist_trans`

**必选参数 :** `radioId`、`programId`、`position`

**可选参数 :** `limit=200`、`offset=0`

`radioId` 为播客 ID，`programId` 为要移动的节目 ID，`position` 为目标位置。

```rust
let query = Query::new()
    .param("position", "1")
    .param("programId", "123")
    .param("radioId", "456");
let response = client.voicelist_trans(&query).await?;
```

## 推荐与私人漫游

### 获取「不感兴趣」歌曲列表

**方法名 :** `dislike_list`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.dislike_list(&query).await?;
```

### 获取历史日推可用日期列表

**方法名 :** `history_recommend_songs`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.history_recommend_songs(&query).await?;
```

### 获取历史日推详情数据

**方法名 :** `history_recommend_songs_detail`

**必选参数 :** `date`

`date` 取 `history_recommend_songs` 返回的可用日期。

```rust
let query = Query::new().param("date", "2020-06-21");
let response = client.history_recommend_songs_detail(&query).await?;
```

### 推荐歌单

**方法名 :** `personalized`

**可选参数 :** `limit=30`

```rust
let query = Query::new().param("limit", "1");
let response = client.personalized(&query).await?;
```

### 推荐电台

**方法名 :** `personalized_djprogram`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.personalized_djprogram(&query).await?;
```

### 推荐 MV

**方法名 :** `personalized_mv`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.personalized_mv(&query).await?;
```

### 推荐新音乐

**方法名 :** `personalized_newsong`

**可选参数 :** `limit=10`、`areaId=0`

```rust
let query = Query::new();
let response = client.personalized_newsong(&query).await?;
```

### 独家放送(入口列表)

**方法名 :** `personalized_privatecontent`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.personalized_privatecontent(&query).await?;
```

### 独家放送列表

**方法名 :** `personalized_privatecontent_list`

**可选参数 :** `offset=0`、`limit=60`

```rust
let query = Query::new().param("limit", "1").param("offset", "2");
let response = client.personalized_privatecontent_list(&query).await?;
```

### 推荐节目

**方法名 :** `program_recommend`

**可选参数 :** `type`、`limit=10`、`offset=0`

```rust
let query = Query::new().param("limit", "5");
let response = client.program_recommend(&query).await?;
```

### 每日风格推荐场景配置列表获取

**方法名 :** `recommend_category_configs`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.recommend_category_configs(&query).await?;
```

### 保存每日风格推荐偏好

**方法名 :** `recommend_category_set`

**必选参数 :** `tags`、`category`

从 `recommend_category_configs` 取得分类和标签。`category` 是单个分类 ID，`tags` 是逗号分隔的标签 ID。

示例输入：`category_id` 为 `&str`。

```rust
let query = Query::new().param("tags", "1000,1010").param("category", category_id);
let response = client.recommend_category_set(&query).await?;
```

### 每日推荐风格歌曲

**方法名 :** `recommend_category_songs`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.recommend_category_songs(&query).await?;
```

### 每日推荐歌单

**方法名 :** `recommend_resource`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.recommend_resource(&query).await?;
```

### 每日推荐歌曲

**方法名 :** `recommend_songs`

**可选参数 :** `afresh`

```rust
let query = Query::new();
let response = client.recommend_songs(&query).await?;
```

### 标记日推歌曲为不感兴趣

**方法名 :** `recommend_songs_dislike`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "168091");
let response = client.recommend_songs_dislike(&query).await?;
```

### 每日推荐歌曲 - v1

**方法名 :** `recommend_songs_v1`

**可选参数 :** `ispush=false`

```rust
let query = Query::new().param("ispush", "true");
let response = client.recommend_songs_v1(&query).await?;
```

### 将歌曲移出私人 FM 推荐

**方法名 :** `fm_trash`

**必选参数 :** `id`

**可选参数 :** `time=25`

```rust
let query = Query::new().param("id", "347230");
let response = client.fm_trash(&query).await?;
```

### 私人 FM

**方法名 :** `personal_fm`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.personal_fm(&query).await?;
```

### 私人 FM 模式选择

**方法名 :** `personal_fm_mode`

**可选参数 :** `limit=3`、`mode`、`submode`

`mode` 可传 `DEFAULT`、`FAMILIAR`、`EXPLORE`、`SCENE_RCMD` 或 `aidj`。场景模式可用 `submode` 指定 `EXERCISE`、`FOCUS`、`NIGHT_EMO`。

```rust
let query = Query::new().param("mode", "FAMILIAR");
let response = client.personal_fm_mode(&query).await?;
```

### 相似歌手

**方法名 :** `simi_artist`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "6452");
let response = client.simi_artist(&query).await?;
```

### 相似 MV

**方法名 :** `simi_mv`

**必选参数 :** `mvid`

```rust
let query = Query::new().param("mvid", "5436712");
let response = client.simi_mv(&query).await?;
```

### 相似歌单

**方法名 :** `simi_playlist`

**必选参数 :** `id`

**可选参数 :** `limit=50`、`offset=0`

`id` 是歌曲 ID，返回包含此歌的相似歌单。

```rust
let query = Query::new().param("id", "347230");
let response = client.simi_playlist(&query).await?;
```

### 相似歌曲

**方法名 :** `simi_song`

**必选参数 :** `id`

**可选参数 :** `limit=50`、`offset=0`

```rust
let query = Query::new().param("id", "347230");
let response = client.simi_song(&query).await?;
```

### 最近听了这首歌的用户

**方法名 :** `simi_user`

**必选参数 :** `id`

**可选参数 :** `limit=50`、`offset=0`

```rust
let query = Query::new().param("id", "347230");
let response = client.simi_user(&query).await?;
```

### 插播相似歌曲

**方法名 :** `song_simi_get`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "186016");
let response = client.song_simi_get(&query).await?;
```

### 私人 DJ 推荐内容

**方法名 :** `aidj_content_rcmd`

**可选参数 :** `latitude`、`longitude`

只有同时提供 `latitude` 和 `longitude` 时才会附带位置。

```rust
let query = Query::new();
let response = client.aidj_content_rcmd(&query).await?;
```

### 心动模式/智能播放

**方法名 :** `playmode_intelligence_list`

**必选参数 :** `id`、`pid`

**可选参数 :** `count=1`、`sid=id`

`pid` 为歌单 ID，`id` 为歌曲 ID；未传起始歌曲 `sid` 时使用 `id`。

```rust
let query = Query::new()
    .param("id", "33894312")
    .param("pid", "24381616")
    .param("sid", "36871368");
let response = client.playmode_intelligence_list(&query).await?;
```

### 歌曲向量

**方法名 :** `playmode_song_vector`

**必选参数 :** `ids`

`ids` 为歌曲 ID 列表字符串，客户端原样转发。

```rust
let query = Query::new().param("ids", "[186016,347230]");
let response = client.playmode_song_vector(&query).await?;
```

## 排行榜

### 获取指定维度音乐排行榜详情

**方法名 :** `chart_detail`

**必选参数 :** `chartCode`、`targetId`、`targetType`

示例输入：`chart_code`、`target_id`、`target_type` 为 `&str`。

```rust
let query = Query::new()
    .param("chartCode", chart_code)
    .param("targetId", target_id)
    .param("targetType", target_type);
let response = client.chart_detail(&query).await?;
```

### 获取指定维度音乐排行榜列表

**方法名 :** `chart_song_detail`

**必选参数 :** `chartCode`、`targetId`、`targetType`

示例输入：`chart_code`、`target_id`、`target_type` 为 `&str`。

```rust
let query = Query::new()
    .param("chartCode", chart_code)
    .param("targetId", target_id)
    .param("targetType", target_type);
let response = client.chart_song_detail(&query).await?;
```

### 新碟上架

**方法名 :** `top_album`

**可选参数 :** `area=ALL`、`limit=50`、`offset=0`、`type=new`、`year=UTC 当年`、`month=UTC 当月`

不指定年月时使用当前 UTC 年月。

```rust
let query = Query::new()
    .param("offset", "0")
    .param("limit", "30")
    .param("year", "2019")
    .param("month", "6");
let response = client.top_album(&query).await?;
```

### 热门歌手

**方法名 :** `top_artists`

**可选参数 :** `limit=50`、`offset=0`

```rust
let query = Query::new().param("offset", "0").param("limit", "30");
let response = client.top_artists(&query).await?;
```

### 单个排行榜详情（旧版）

**方法名 :** `top_list`

**必选参数 :** `id`

`id` 是榜单对应的歌单 ID。查询所有榜单请调用 `toplist`。

```rust
let query = Query::new().param("id", "2809577409");
let response = client.top_list(&query).await?;
```

### MV 排行榜

**方法名 :** `top_mv`

**可选参数 :** `area`、`limit=30`、`offset=0`

```rust
let query = Query::new().param("limit", "10");
let response = client.top_mv(&query).await?;
```

### 歌单 (网友精选碟)

**方法名 :** `top_playlist`

**可选参数 :** `cat=全部`、`order=hot`、`limit=50`、`offset=0`

`order=hot` 按热门，`new` 按最新。`cat` 为歌单分类名称。

```rust
let query = Query::new().param("limit", "10").param("order", "new");
let response = client.top_playlist(&query).await?;
```

### 获取精品歌单

**方法名 :** `top_playlist_highquality`

**可选参数 :** `cat=全部`、`limit=50`、`before=0`

下一页将上一页最后一项的 `updateTime` 传给 `before`。

```rust
let query = Query::new().param("before", "1503639064232").param("limit", "3");
let response = client.top_playlist_highquality(&query).await?;
```

### 新歌速递

**方法名 :** `top_song`

**可选参数 :** `type=0`

`type` 指地区，`0` 全部、`7` 华语、`96` 欧美、`8` 日本、`16` 韩国。

```rust
let query = Query::new().param("type", "96");
let response = client.top_song(&query).await?;
```

### 排行榜总表

**方法名 :** `toplist`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.toplist(&query).await?;
```

### 歌手榜

**方法名 :** `toplist_artist`

**可选参数 :** `type=1`、`limit=100`、`offset=0`

`type`：`1` 华语、`2` 欧美、`3` 韩国、`4` 日本。

```rust
let query = Query::new();
let response = client.toplist_artist(&query).await?;
```

### 所有榜单内容摘要

**方法名 :** `toplist_detail`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.toplist_detail(&query).await?;
```

### 所有榜单内容摘要 V2

**方法名 :** `toplist_detail_v2`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.toplist_detail_v2(&query).await?;
```

## 云盘

根据手头的数据选择一种流程，不要把所有方法依次执行：

- **有本地音频字节**：直接调用 `cloud`，包括检查、必要的文件传输、信息提交与发布。
- **应用自行传输文件**：先调 `cloud_upload_token`，依据 `needUpload` 决定是否直传；文件就绪后调 `cloud_upload_complete`。二者都不代替实际的文件传输。
- **服务端已有可导入音源**：调用 `cloud_import`，或先 `cloud_import_check`，核实结果后显式提供 `songId`。

复合上传会检查阶段结果，失败时返回错误。末尾的单步接口保留各自响应，调用方应检查 `require_success()` 和后续所需的字段。示例中的 `audio_md5` 是同一份文件的 MD5 十六进制字符串，`size_bytes` 是十进制字节数。`filename` 是带扩展名的文件名，`song` 是展示名称。

### 我的云盘

**方法名 :** `user_cloud`

**可选参数 :** `limit=30`、`offset=0`

```rust
let query = Query::new();
let response = client.user_cloud(&query).await?;
```

### 云盘数据详情

**方法名 :** `user_cloud_detail`

**必选参数 :** `id`

`id` 支持多个云盘歌曲 ID，用逗号分隔。

```rust
let query = Query::new().param("id", "5374627");
let response = client.user_cloud_detail(&query).await?;
```

### 云盘歌曲删除

**方法名 :** `user_cloud_del`

**必选参数 :** `id`

每次仅发送一个云盘歌曲 ID。

```rust
let query = Query::new().param("id", "5374627");
let response = client.user_cloud_del(&query).await?;
```

### 获取云盘歌曲下载地址

**方法名 :** `song_cloud_download`

**必选参数 :** `id`

示例输入：`cloud_song_id` 为 `&str`。

```rust
let query = Query::new().param("id", cloud_song_id);
let response = client.song_cloud_download(&query).await?;
```

### 获取云盘歌词

**方法名 :** `cloud_lyric_get`

**必选参数 :** `uid`、`sid`

`uid` 是用户 ID，`sid` 是云盘歌曲 ID。

```rust
let query = Query::new().param("uid", "32953014").param("sid", "5374627");
let response = client.cloud_lyric_get(&query).await?;
```

### 云盘歌曲信息匹配纠正

**方法名 :** `cloud_match`

**必选参数 :** `uid`、`sid`、`asid`

`uid` 为用户 ID，`sid` 为云盘歌曲 ID，`asid` 为要匹配的曲库歌曲 ID。取消匹配传 `asid=0`。

```rust
let query = Query::new()
    .param("uid", "32953014")
    .param("sid", "5374627")
    .param("asid", "186016");
let response = client.cloud_match(&query).await?;
```

### 上传本地音乐并发布到云盘

文件或图片上传收到明确的 `offset`、`size` 时，必须与实际发送的字节数一致，否则中止后续写入。仅返回成功状态、未提供长度的回执仍可使用。

**方法名 :** `cloud`

**签名 :** `pub async fn cloud(&self, query: &Query, file_name: &str, file_data: Vec<u8>, file_mimetype: Option<&str>) -> Result<ApiResponse>`

**可选参数 :** `song`、`artist=未知艺术家`、`album=未知专辑`、`bitrate=999000`

传入音频文件名、完整字节和 MIME 类型。客户端由字节计算 MD5 和文件大小，不读取磁盘或提取音频标签。`song` 缺省时用清理后的文件主名。依次检查、分配资源、按需上传、提交信息并发布；即使 `needUpload=false` 仍提交信息并发布。`body` 保留检查结果并合入发布字段，同名字段以发布结果为准。 例如 `field.recording.mp3` 的默认歌名为 `field_recording`。

示例输入：`audio_bytes` 为 `Vec<u8>`。

```rust
let query = Query::new().param("song", "林间清晨").param("artist", "听风");
let response = client
    .cloud(&query, "field.recording.mp3", audio_bytes, Some("audio/mpeg"))
    .await?;
```

### 获取上传凭证和地址

**方法名 :** `cloud_upload_token`

**必选参数 :** `filename`、`md5`、`fileSize`

**可选参数 :** `bitrate=999000`

`fileSize` 传正整数字节数。依次检查、申请 NOS 凭证并查询上传地址，**不发送音频也不发布**。`body.data` 含 `needUpload`、`songId`、`uploadToken`、`objectKey`、`resourceId`、`uploadUrl`、`bucket`、`md5`、`fileSize`、`filename`。`needUpload=true` 时须先直传；为 `false` 时可直接完成发布。不要记录凭证或完整回包。

示例输入：`audio_md5`、`size_bytes` 为 `&str`。

```rust
let query = Query::new()
    .param("filename", "field.recording.mp3")
    .param("md5", audio_md5)
    .param("fileSize", size_bytes);
let response = client.cloud_upload_token(&query).await?;
let upload = &response.body["data"];
```

### 完成云盘上传并发布

**方法名 :** `cloud_upload_complete`

**必选参数 :** `songId`、`resourceId`、`md5`、`filename`

**可选参数 :** `song`、`artist=未知艺术家`、`album=未知专辑`、`bitrate=999000`

如需实际传输，必须先完成文件直传。使用凭证步骤返回的 `songId`、`resourceId` 和同一文件的 `md5`、`filename`。`song` 默认用去掉最后一个扩展名的文件主名。提交信息后使用这一步返回的新 ID 发布；`body.data` 包含 `songId` 和发布结果。

示例输入：`song_id`、`resource_id`、`audio_md5` 为 `&str`。

```rust
let query = Query::new()
    .param("songId", song_id)
    .param("resourceId", resource_id)
    .param("md5", audio_md5)
    .param("filename", "field.recording.mp3")
    .param("song", "林间清晨");
let response = client.cloud_upload_complete(&query).await?;
let published_id = &response.body["data"]["songId"];
```

### 检查音乐能否直接导入

**方法名 :** `cloud_import_check`

**必选参数 :** `md5`、`fileSize`、`bitrate`

**可选参数 :** `id=-2`

`id` 是原始歌曲 ID，默认为 `-2`；`fileSize` 为文件字节数。检查 `body.data[0].upload`（`0` 可导入、`1` 已在云盘、`2` 不可导入），允许导入时取 `body.data[0].songId`。

示例输入：`audio_md5`、`size_bytes` 为 `&str`。

```rust
let query = Query::new()
    .param("md5", audio_md5)
    .param("fileSize", size_bytes)
    .param("bitrate", "320000");
let response = client.cloud_import_check(&query).await?;
response.require_success()?;
let candidate = &response.body["data"][0];
```

### 导入已匹配的音乐

**方法名 :** `cloud_import`

**必选参数 :** `song`

**可选参数 :** `songId`、`md5`、`fileSize`、`id=-2`、`fileType=mp3`、`artist=未知`、`album=未知`、`bitrate`

传入 `song`（不带扩展名）。**未提供 `songId` 时**还必须传 `md5`、正整数字节数 `fileSize`、`bitrate`；先调用 `cloud_import_check`，使用 `body.data[0].songId`。检查项有 `upload` 时只接受 `0` 或 `"0"`，其余状态停止导入。**已有检查结果时**可显式传非空 `songId` 跳过检查；此时 `bitrate` 可选。`id` 仅参与检查，不代替 `songId`。该方法不传输文件字节。

示例输入：`audio_md5`、`size_bytes` 为 `&str`。

```rust
let query = Query::new()
    .param("song", "林间清晨")
    .param("fileType", "mp3")
    .param("md5", audio_md5)
    .param("fileSize", size_bytes)
    .param("bitrate", "320000");
let response = client.cloud_import(&query).await?;
```

### 检查云盘音频上传条件

**方法名 :** `cloud_upload_check`

**必选参数 :** `md5`、`length`

**可选参数 :** `bitrate=999000`、`songId=0`、`ext`

`length` 是文件的正整数字节数，不是播放时长。检查业务码后读取 `body.needUpload` 和 `body.songId`。

示例输入：`audio_md5`、`size_bytes` 为 `&str`。

```rust
let query = Query::new()
    .param("md5", audio_md5)
    .param("length", size_bytes)
    .param("ext", "mp3");
let response = client.cloud_upload_check(&query).await?;
response.require_success()?;
```

### 按文件大小检查上传条件

**方法名 :** `cloud_upload_token_check`

**必选参数 :** `md5`、`fileSize`

**可选参数 :** `bitrate=999000`

传正整数字节数 `fileSize`。只执行检查，`body` 包含检查结果，不返回上传地址。

示例输入：`audio_md5`、`size_bytes` 为 `&str`。

```rust
let query = Query::new().param("md5", audio_md5).param("fileSize", size_bytes);
let response = client.cloud_upload_token_check(&query).await?;
response.require_success()?;
```

### 申请 NOS 上传凭证

**方法名 :** `cloud_upload_token_alloc`

**必选参数 :** `filename`、`md5`

只申请文件传输凭证，读取 `body.result`，不执行上传检查、地址查询、传输或发布。文件名保留扩展名。

示例输入：`audio_md5` 为 `&str`。

```rust
let query = Query::new().param("filename", "field.recording.mp3").param("md5", audio_md5);
let response = client.cloud_upload_token_alloc(&query).await?;
response.require_success()?;
```

### 提交云盘音频信息

**方法名 :** `cloud_upload_info`

**必选参数 :** `songId`、`resourceId`、`md5`、`filename`

**可选参数 :** `song`、`artist=未知艺术家`、`album=未知专辑`、`bitrate=999000`

仅提交文件信息。`songId` 来自上传检查，`resourceId` 来自资源分配。`song` 缺省时使用文件主名。请把响应中的 `body.songId` 传给 `cloud_publish`。

示例输入：`song_id`、`resource_id`、`audio_md5` 为 `&str`。

```rust
let query = Query::new()
    .param("songId", song_id)
    .param("resourceId", resource_id)
    .param("md5", audio_md5)
    .param("filename", "field.recording.mp3")
    .param("song", "林间清晨");
let response = client.cloud_upload_info(&query).await?;
response.require_success()?;
```

### 发布云盘歌曲

**方法名 :** `cloud_publish`

**必选参数 :** `songId`

`songId` 用最近一次信息提交返回的 ID，不要假定它与检查阶段相同。

示例输入：`song_id` 为 `&str`。

```rust
let query = Query::new().param("songId", song_id);
let response = client.cloud_publish(&query).await?;
response.require_success()?;
```

### 提交已上传文件的信息

**方法名 :** `cloud_upload_complete_info`

**必选参数 :** `songId`、`resourceId`、`md5`、`filename`

**可选参数 :** `song`、`artist=未知艺术家`、`album=未知专辑`、`bitrate=999000`

与 `cloud_upload_info` 相同，只提交信息；`song` 缺省时取文件主名。将返回的 `body.songId` 用于发布。

示例输入：`song_id`、`resource_id`、`audio_md5` 为 `&str`。

```rust
let query = Query::new()
    .param("songId", song_id)
    .param("resourceId", resource_id)
    .param("md5", audio_md5)
    .param("filename", "field.recording.mp3")
    .param("song", "林间清晨");
let response = client.cloud_upload_complete_info(&query).await?;
response.require_success()?;
```

### 发布已完成信息提交的歌曲

**方法名 :** `cloud_upload_complete_pub`

**必选参数 :** `songId`

只发布，使用 `cloud_upload_complete_info` 返回的 `songId`。

示例输入：`song_id` 为 `&str`。

```rust
let query = Query::new().param("songId", song_id);
let response = client.cloud_upload_complete_pub(&query).await?;
response.require_success()?;
```

## 私信与动态

### 通知-评论

**方法名 :** `msg_comments`

**必选参数 :** `uid`

**可选参数 :** `before=-1`、`limit=30`

```rust
let query = Query::new().param("uid", "32953014");
let response = client.msg_comments(&query).await?;
```

### 提及我的通知

**方法名 :** `msg_forwards`

**可选参数 :** `offset=0`、`limit=30`

```rust
let query = Query::new().param("limit", "3");
let response = client.msg_forwards(&query).await?;
```

### 通知列表

**方法名 :** `msg_notices`

**可选参数 :** `limit=30`、`lasttime=-1`

```rust
let query = Query::new().param("limit", "3");
let response = client.msg_notices(&query).await?;
```

### 私信列表

**方法名 :** `msg_private`

**可选参数 :** `offset=0`、`limit=30`

```rust
let query = Query::new().param("limit", "3");
let response = client.msg_private(&query).await?;
```

### 私信内容

**方法名 :** `msg_private_history`

**必选参数 :** `uid`

**可选参数 :** `limit=30`、`before=0`

```rust
let query = Query::new().param("uid", "9003");
let response = client.msg_private_history(&query).await?;
```

### 最近联系人

**方法名 :** `msg_recentcontact`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.msg_recentcontact(&query).await?;
```

### 获取动态列表

**方法名 :** `event`

**可选参数 :** `pagesize=20`、`lasttime=-1`

下一页使用上次返回的 `lasttime`，数量参数拼作 `pagesize`。

```rust
let query = Query::new().param("pagesize", "30").param("lasttime", "1556740526369");
let response = client.event(&query).await?;
```

### 删除用户动态

**方法名 :** `event_del`

**必选参数 :** `evId`

```rust
let query = Query::new().param("evId", "6712917601");
let response = client.event_del(&query).await?;
```

### 转发用户动态

**方法名 :** `event_forward`

**必选参数 :** `uid`、`evId`、`forwards`

```rust
let query = Query::new()
    .param("evId", "6712917601")
    .param("uid", "32953014")
    .param("forwards", "测试内容");
let response = client.event_forward(&query).await?;
```

### 修改本人动态的可见权限

**方法名 :** `event_privacy`

**必选参数 :** `evId`、`privacy`

`evId` 不能为空；`privacy` 仅接受 `0`、`1`、`2`、`6`。

示例输入：`event_id` 为 `&str`。

```rust
let query = Query::new().param("privacy", "2").param("evId", event_id);
let response = client.event_privacy(&query).await?;
```

### 动态搜索

**方法名 :** `event_search`

**必选参数 :** `keyword` 或 `keywords`

**可选参数 :** `limit=30`、`offset=0`

优先读非空的 `keyword`，否则读 `keywords`。

```rust
let query = Query::new().param("keyword", "海阔天空").param("limit", "10");
let response = client.event_search(&query).await?;
```

### 发送私信(带专辑)

**方法名 :** `send_album`

**必选参数 :** `user_ids`、`id`、`msg`

`user_ids` 为接收者的用户 ID，多个用逗号分隔，不加方括号。

```rust
let query = Query::new().param("user_ids", "1").param("id", "351318").param("msg", "测试");
let response = client.send_album(&query).await?;
```

### 发送私信(带歌单)

**方法名 :** `send_playlist`

**必选参数 :** `user_ids`、`msg`、`playlist`

`playlist` 是歌单 ID。`user_ids` 为逗号分隔的接收者 ID，不加方括号。

```rust
let query = Query::new()
    .param("msg", "test")
    .param("user_ids", "475625142")
    .param("playlist", "705123491");
let response = client.send_playlist(&query).await?;
```

### 发送私信(带歌曲)

**方法名 :** `send_song`

**必选参数 :** `user_ids`、`id`、`msg`

`user_ids` 为接收者的用户 ID，多个用逗号分隔，不加方括号。

```rust
let query = Query::new().param("user_ids", "1").param("id", "351318").param("msg", "测试");
let response = client.send_song(&query).await?;
```

### 发送私信

**方法名 :** `send_text`

**必选参数 :** `user_ids`、`msg`

`user_ids` 为接收者的用户 ID，多个用逗号分隔，不加方括号。

```rust
let query = Query::new().param("user_ids", "32953014").param("msg", "test");
let response = client.send_text(&query).await?;
```

### 分享到动态

**方法名 :** `share_resource`

**必选参数 :** `id`

**可选参数 :** `type=song`、`msg`

`type` 例如 `song`、`playlist`、`mv`、`djradio`、`djprogram`、`album`。

```rust
let query = Query::new().param("id", "1297494209").param("msg", "测试");
let response = client.share_resource(&query).await?;
```

### 私信和通知接口

**方法名 :** `pl_count`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.pl_count(&query).await?;
```

### 获取热门话题

**方法名 :** `hot_topic`

**可选参数 :** `limit=20`、`offset=0`

```rust
let query = Query::new().param("limit", "30").param("offset", "30");
let response = client.hot_topic(&query).await?;
```

### 获取话题详情

**方法名 :** `topic_detail`

**必选参数 :** `actid`

```rust
let query = Query::new().param("actid", "111551188");
let response = client.topic_detail(&query).await?;
```

### 话题下的热门动态

**方法名 :** `topic_detail_event_hot`

**必选参数 :** `actid`

```rust
let query = Query::new().param("actid", "111551188");
let response = client.topic_detail_event_hot(&query).await?;
```

### 收藏的专栏

**方法名 :** `topic_sublist`

**可选参数 :** `limit=50`、`offset=0`

```rust
let query = Query::new().param("limit", "2").param("offset", "1");
let response = client.topic_sublist(&query).await?;
```

## 最近播放与听歌足迹

### 最近听歌列表

**方法名 :** `recent_listen_list`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.recent_listen_list(&query).await?;
```

### 最近播放-专辑

**方法名 :** `record_recent_album`

**可选参数 :** `limit=100`

```rust
let query = Query::new().param("limit", "1");
let response = client.record_recent_album(&query).await?;
```

### 最近播放-播客

**方法名 :** `record_recent_dj`

**可选参数 :** `limit=100`

```rust
let query = Query::new().param("limit", "1");
let response = client.record_recent_dj(&query).await?;
```

### 最近播放-歌单

**方法名 :** `record_recent_playlist`

**可选参数 :** `limit=100`

```rust
let query = Query::new().param("limit", "1");
let response = client.record_recent_playlist(&query).await?;
```

### 最近播放-歌曲

**方法名 :** `record_recent_song`

**可选参数 :** `limit=100`

```rust
let query = Query::new().param("limit", "1");
let response = client.record_recent_song(&query).await?;
```

### 最近播放-视频

**方法名 :** `record_recent_video`

**可选参数 :** `limit=100`

```rust
let query = Query::new().param("limit", "1");
let response = client.record_recent_video(&query).await?;
```

### 最近播放-声音

**方法名 :** `record_recent_voice`

**可选参数 :** `limit=100`

```rust
let query = Query::new().param("limit", "1");
let response = client.record_recent_voice(&query).await?;
```

### 本周/本月收听时长

**方法名 :** `listen_data_realtime_report`

**可选参数 :** `type=week`

`type` 为 `week` 或 `month`。

```rust
let query = Query::new().param("type", "month");
let response = client.listen_data_realtime_report(&query).await?;
```

### 周/月/年收听报告

**方法名 :** `listen_data_report`

**可选参数 :** `type=week`、`endTime`

`type` 为 `week`、`month` 或 `year`；查询特定周期时提供 `endTime`。

```rust
let query = Query::new().param("type", "month");
let response = client.listen_data_report(&query).await?;
```

### 听歌足迹 - 歌曲播放排行 (Top20)

**方法名 :** `listen_data_song_play_rank`

**可选参数 :** `type=month`、`endTime`

```rust
let query = Query::new().param("type", "month");
let response = client.listen_data_song_play_rank(&query).await?;
```

### 今日收听

**方法名 :** `listen_data_today_song`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.listen_data_today_song(&query).await?;
```

### 总收听时长

**方法名 :** `listen_data_total`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.listen_data_total(&query).await?;
```

### 年度听歌足迹

**方法名 :** `listen_data_year_report`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.listen_data_year_report(&query).await?;
```

### 年度听歌报告

**方法名 :** `summary_annual`

**可选参数 :** `year=2023`

```rust
let query = Query::new().param("year", "2024");
let response = client.summary_annual(&query).await?;
```

### 回忆坐标

**方法名 :** `music_first_listen_info`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "186016");
let response = client.music_first_listen_info(&query).await?;
```

## 会员与签到

### VIP 成长值

**方法名 :** `vip_growthpoint`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.vip_growthpoint(&query).await?;
```

### VIP 成长值获取记录

**方法名 :** `vip_growthpoint_details`

**可选参数 :** `limit=20`、`offset=0`

```rust
let query = Query::new().param("limit", "10");
let response = client.vip_growthpoint_details(&query).await?;
```

### 领取 VIP 成长值

**方法名 :** `vip_growthpoint_get`

**必选参数 :** `ids`

```rust
let query = Query::new().param("ids", "7043206830_7");
let response = client.vip_growthpoint_get(&query).await?;
```

### 一键领取所有会员成长值

**方法名 :** `vip_growthpoint_getall`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.vip_growthpoint_getall(&query).await?;
```

### 获取 VIP 信息

**方法名 :** `vip_info`

**可选参数 :** `uid`

```rust
let query = Query::new().param("uid", "32953014");
let response = client.vip_info(&query).await?;
```

### 获取 VIP 信息(app 端)

**方法名 :** `vip_info_v2`

**可选参数 :** `uid`

```rust
let query = Query::new();
let response = client.vip_info_v2(&query).await?;
```

### 黑胶乐签打卡

**方法名 :** `vip_sign`

无需额外的 `Query` 业务参数。

依次执行任务签到和打卡详情查询。响应外层 `code=200` 不代表打卡成功；两步业务码均为 `200` 时 `body.signed` 才为 `true`。原始结果分别在 `body.taskSign`、`body.checkinDetail`。

```rust
let query = Query::new();
let response = client.vip_sign(&query).await?;
let signed = response.body["signed"].as_bool() == Some(true);
```

### 黑胶乐签打卡详情

**方法名 :** `vip_sign_detail`

**可选参数 :** `timestamp`

`timestamp` 为毫秒时间戳。省略时不指定打卡日期。

示例输入：`timestamp_ms` 为 `&str`。

```rust
let query = Query::new().param("timestamp", timestamp_ms);
let response = client.vip_sign_detail(&query).await?;
```

### 黑胶乐签打卡历史 / 状态查询

**方法名 :** `vip_sign_history`

**可选参数 :** `type=0`

`type=0` 用户信息栏，`1` 黑胶乐签。

```rust
let query = Query::new().param("type", "1");
let response = client.vip_sign_history(&query).await?;
```

### 黑胶乐签打卡信息

**方法名 :** `vip_sign_info`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.vip_sign_info(&query).await?;
```

### VIP 任务

**方法名 :** `vip_tasks`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.vip_tasks(&query).await?;
```

### 会员任务 - 新版

**方法名 :** `vip_tasks_v1`

**可选参数 :** `id`

可指定用户 `id`，缺省时不发送用户 ID。

```rust
let query = Query::new().param("id", "32953014");
let response = client.vip_tasks_v1(&query).await?;
```

### 黑胶时光机

**方法名 :** `vip_timemachine`

**可选参数 :** `startTime`、`endTime`、`limit=60`

```rust
let query = Query::new()
    .param("startTime", "1638288000000")
    .param("endTime", "1640966399999")
    .param("limit", "10");
let response = client.vip_timemachine(&query).await?;
```

### 签到

**方法名 :** `daily_signin`

**可选参数 :** `type=0`

`type=0` 为安卓端签到，`1` 为网页或 PC 端签到。

```rust
let query = Query::new();
let response = client.daily_signin(&query).await?;
```

### 乐签信息

**方法名 :** `sign_happy_info`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.sign_happy_info(&query).await?;
```

### 签到进度

**方法名 :** `signin_progress`

**可选参数 :** `moduleId=1207signin-1207signin`

```rust
let query = Query::new().param("moduleId", "1207signin-1207signin");
let response = client.signin_progress(&query).await?;
```

## 云贝与广告

### 云贝签到信息

**方法名 :** `yunbei`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.yunbei(&query).await?;
```

### 云贝支出记录

**方法名 :** `yunbei_expense`

**可选参数 :** `limit=10`、`offset=0`

```rust
let query = Query::new().param("limit", "1");
let response = client.yunbei_expense(&query).await?;
```

### 云贝账户信息

**方法名 :** `yunbei_info`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.yunbei_info(&query).await?;
```

### 云贝推歌

**方法名 :** `yunbei_rcmd_song`

**必选参数 :** `id`

**可选参数 :** `reason=好歌献给你`、`yunbeiNum=10`

`yunbeiNum` 是推歌花费的云贝数量。

```rust
let query = Query::new().param("id", "65528").param("reason", "人间好声音推荐给你听");
let response = client.yunbei_rcmd_song(&query).await?;
```

### 云贝推歌历史记录

**方法名 :** `yunbei_rcmd_song_history`

**可选参数 :** `size=20`、`cursor`

```rust
let query = Query::new().param("size", "10");
let response = client.yunbei_rcmd_song_history(&query).await?;
```

### 云贝收入

**方法名 :** `yunbei_receipt`

**可选参数 :** `limit=10`、`offset=0`

```rust
let query = Query::new().param("limit", "1");
let response = client.yunbei_receipt(&query).await?;
```

### 云贝签到

**方法名 :** `yunbei_sign`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.yunbei_sign(&query).await?;
```

### 完成云贝任务

**方法名 :** `yunbei_task_finish`

**必选参数 :** `userTaskId`

**可选参数 :** `depositCode=0`

```rust
let query = Query::new().param("userTaskId", "5146243240").param("depositCode", "0");
let response = client.yunbei_task_finish(&query).await?;
```

### 云贝广告任务 - 完成任务领取云贝

**方法名 :** `yunbei_task_finish_v1`

**可选参数 :** `yunbeiAmount=150`

示例输入：`yunbei_amount` 为 `&str`。

```rust
let query = Query::new().param("yunbeiAmount", yunbei_amount);
let response = client.yunbei_task_finish_v1(&query).await?;
```

### 云贝广告任务 - 查询今日任务状态

**方法名 :** `yunbei_task_list_v1`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.yunbei_task_list_v1(&query).await?;
```

### 云贝广告任务 - 获取推荐歌曲

**方法名 :** `yunbei_task_recommend_song`

**可选参数 :** `offset=0`、`limit=10`

```rust
let query = Query::new().param("offset", "0");
let response = client.yunbei_task_recommend_song(&query).await?;
```

### 云贝所有任务

**方法名 :** `yunbei_tasks`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.yunbei_tasks(&query).await?;
```

### 待完成的云贝任务

**方法名 :** `yunbei_tasks_todo`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.yunbei_tasks_todo(&query).await?;
```

### 云贝今日签到信息

**方法名 :** `yunbei_today`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.yunbei_today(&query).await?;
```

### 获取广告

**方法名 :** `ad_get`

**可选参数 :** `type_ids=["400002_0"]`

`type_ids` 为广告位 ID 的 JSON 数组字符串。包装后的 `body` 含 `ads`、`message` 和 `extra.reqId`。请求 ID 取自 `Object.values(ads)` 的首项：数组取第一项；对象优先选择最小的规范数组下标，否则按服务端返回的键顺序取第一项。首项没有请求 ID 时返回空字符串。

```rust
let query = Query::new().param("type_ids", r#"["400002_0"]"#);
let response = client.ad_get(&query).await?;
```

### 获取免费听时长状态

**方法名 :** `ad_listening_rights`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.ad_listening_rights(&query).await?;
```

### 领取广告权益

**方法名 :** `ad_listening_rights_gain`

**必选参数 :** `reqUid`

**可选参数 :** `rightsGainMethod=2`、`creativeType=36`、`playContinuously`、`appInfo`、`generalRightsInfo`、`rightsExtJson`、`contextInfo`、`exposureTime`、`clickTime`、`uid`、`extraRightsType`、`source`、`extraRightsGainMethod`、`extraRightsGainDuration`、`nextRightsGainDuration`、`rightsGainType`、`rightsGainDuration`、`gainMethodStep`、`installed`、`sniffTime`

使用真实广告流程返回的 `reqUid` 和对应上下文。不会自动获取广告或补造事件时间。`contextInfo`、`appInfo` 为 JSON 字符串，`appInfo` 必须可解析；`playContinuously` 按非空字符串为真，`sniffTime` 仅领取方式 `3`、`6` 使用。业务结果位于 `body.data`，不是外层 `code`。

示例输入：`ad_request_id`、`ad_context_json`、`exposure_time`、`click_time` 为 `&str`。

```rust
let query = Query::new()
    .param("reqUid", ad_request_id)
    .param("contextInfo", ad_context_json)
    .param("exposureTime", exposure_time)
    .param("clickTime", click_time);
let response = client.ad_listening_rights_gain(&query).await?;
```

## 曲风与乐谱

### 曲风-专辑

**方法名 :** `style_album`

**必选参数 :** `tagId`

**可选参数 :** `cursor=0`、`size=20`、`sort=0`

`tagId` 来自 `style_list`。`sort=0` 按热度，`1` 按时间。下一页传服务端返回的 `cursor`。

```rust
let query = Query::new().param("tagId", "1000");
let response = client.style_album(&query).await?;
```

### 曲风-歌手

**方法名 :** `style_artist`

**必选参数 :** `tagId`

**可选参数 :** `cursor=0`、`size=20`

```rust
let query = Query::new().param("tagId", "1000");
let response = client.style_artist(&query).await?;
```

### 曲风详情

**方法名 :** `style_detail`

**必选参数 :** `tagId`

```rust
let query = Query::new().param("tagId", "1000");
let response = client.style_detail(&query).await?;
```

### 曲风列表

**方法名 :** `style_list`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.style_list(&query).await?;
```

### 曲风-歌单

**方法名 :** `style_playlist`

**必选参数 :** `tagId`

**可选参数 :** `cursor=0`、`size=20`

```rust
let query = Query::new().param("tagId", "1000");
let response = client.style_playlist(&query).await?;
```

### 曲风偏好

**方法名 :** `style_preference`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.style_preference(&query).await?;
```

### 曲风-歌曲

**方法名 :** `style_song`

**必选参数 :** `tagId`

**可选参数 :** `cursor=0`、`size=20`、`sort=0`

`tagId` 来自 `style_list`。`sort=0` 按热度，`1` 按时间。下一页传服务端返回的 `cursor`。

```rust
let query = Query::new().param("tagId", "1010").param("sort", "1");
let response = client.style_song(&query).await?;
```

### 乐谱列表

**方法名 :** `sheet_list`

**必选参数 :** `id`

**可选参数 :** `ab=b`

`id` 为歌曲 ID。

```rust
let query = Query::new().param("id", "1815684465");
let response = client.sheet_list(&query).await?;
```

### 乐谱内容

**方法名 :** `sheet_preview`

**必选参数 :** `id`

`id` 为乐谱 ID，可从 `sheet_list` 获取。

```rust
let query = Query::new().param("id", "143190");
let response = client.sheet_preview(&query).await?;
```

## 音乐人与创作者

### 创作者认证信息获取

**方法名 :** `creator_authinfo_get`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.creator_authinfo_get(&query).await?;
```

### 阈值详情获取

**方法名 :** `threshold_detail_get`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.threshold_detail_get(&query).await?;
```

### 账号云豆数

**方法名 :** `musician_cloudbean`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.musician_cloudbean(&query).await?;
```

### 领取云豆

**方法名 :** `musician_cloudbean_obtain`

**必选参数 :** `id`、`period`

`id` 与 `period` 取自相应的任务。

```rust
let query = Query::new().param("id", "7036416928").param("period", "1");
let response = client.musician_cloudbean_obtain(&query).await?;
```

### 音乐人数据概况

**方法名 :** `musician_data_overview`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.musician_data_overview(&query).await?;
```

### 音乐人播放趋势

**方法名 :** `musician_play_trend`

**必选参数 :** `startTime`、`endTime`

`startTime` 和 `endTime` 用 `YYYY-MM-DD` 日期。

```rust
let query = Query::new().param("startTime", "2021-05-24").param("endTime", "2021-05-30");
let response = client.musician_play_trend(&query).await?;
```

### 音乐人签到

**方法名 :** `musician_sign`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.musician_sign(&query).await?;
```

### 音乐人任务

**方法名 :** `musician_tasks`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.musician_tasks(&query).await?;
```

### 音乐人任务(新)

**方法名 :** `musician_tasks_new`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.musician_tasks_new(&query).await?;
```

### 音乐人黑胶会员任务

**方法名 :** `musician_vip_tasks`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.musician_vip_tasks(&query).await?;
```

## 粉丝中心与乐迷团

### 乐迷团详情

**方法名 :** `fans_group_detail`

**必选参数 :** `groupId` 或 `id`

**可选参数 :** `scene`

优先读取非空 `groupId`，否则取 `id`。

示例输入：`group_id` 为 `&str`。

```rust
let query = Query::new().param("groupId", group_id);
let response = client.fans_group_detail(&query).await?;
```

### 乐迷团推荐笔记

**方法名 :** `fans_group_feed_recommend`

**必选参数 :** `fansGroupId` 或 `groupId`

**可选参数 :** `artistSelf=0`、`cursor=0`、`size=10`

优先读取非空 `fansGroupId`，否则取 `groupId`。

示例输入：`group_id` 为 `&str`。

```rust
let query = Query::new().param("fansGroupId", group_id);
let response = client.fans_group_feed_recommend(&query).await?;
```

### 用户所处乐迷团详情

**方法名 :** `fans_group_user_group_detail`

**必选参数 :** `groupId` 或 `id`

优先读取非空 `groupId`，否则取 `id`。

示例输入：`group_id` 为 `&str`。

```rust
let query = Query::new().param("groupId", group_id);
let response = client.fans_group_user_group_detail(&query).await?;
```

### 获取当前登录用户加入的全部歌手乐迷团列表

**方法名 :** `fans_group_user_groups`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.fans_group_user_groups(&query).await?;
```

### 粉丝年龄分布

**方法名 :** `fanscenter_basicinfo_age_get`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.fanscenter_basicinfo_age_get(&query).await?;
```

### 粉丝性别分布

**方法名 :** `fanscenter_basicinfo_gender_get`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.fanscenter_basicinfo_gender_get(&query).await?;
```

### 粉丝省份分布

**方法名 :** `fanscenter_basicinfo_province_get`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.fanscenter_basicinfo_province_get(&query).await?;
```

### 粉丝中心概览

**方法名 :** `fanscenter_overview_get`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.fanscenter_overview_get(&query).await?;
```

### 粉丝趋势列表

**方法名 :** `fanscenter_trend_list`

**可选参数 :** `startTime`、`endTime`、`type=0`

按需要传入起止时间。缺省时发送空字符串，客户端不自动计算最近七天。

```rust
let query = Query::new()
    .param("startTime", "1638288000000")
    .param("endTime", "1640966399999");
let response = client.fanscenter_trend_list(&query).await?;
```

## 云小编与百科

### 云小编每日抽奖

**方法名 :** `middle_play_do_lottery`

**可选参数 :** `activityId=6501202`、`drawCount=1`

```rust
let query = Query::new();
let response = client.middle_play_do_lottery(&query).await?;
```

### 云小编抽奖剩余次数查询

**方法名 :** `middle_play_lottery_remain_chance`

**可选参数 :** `activityId=6501202`

```rust
let query = Query::new();
let response = client.middle_play_lottery_remain_chance(&query).await?;
```

### 云小编领取任务积分

**方法名 :** `rep_ugc_activity_collect`

**可选参数 :** `activityId=5001`

```rust
let query = Query::new();
let response = client.rep_ugc_activity_collect(&query).await?;
```

### 云小编活动信息

**方法名 :** `rep_ugc_activity_get`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.rep_ugc_activity_get(&query).await?;
```

### 云小编考试状态

**方法名 :** `rep_ugc_exam_info_get`

**必选参数 :** `examType`

```rust
let query = Query::new().param("examType", "musicalStyleEnter");
let response = client.rep_ugc_exam_info_get(&query).await?;
```

### 云小编考试取题

**方法名 :** `rep_ugc_exam_question_single_get`

**必选参数 :** `examType`、`taskId`

示例输入：`task_id` 为 `&str`。

```rust
let query = Query::new().param("examType", "musicalStyleEnter").param("taskId", task_id);
let response = client.rep_ugc_exam_question_single_get(&query).await?;
```

### 云小编考试结果

**方法名 :** `rep_ugc_exam_result_get`

**必选参数 :** `examType`、`taskId`

示例输入：`task_id` 为 `&str`。

```rust
let query = Query::new().param("examType", "musicalStyleEnter").param("taskId", task_id);
let response = client.rep_ugc_exam_result_get(&query).await?;
```

### 云小编考试开始

**方法名 :** `rep_ugc_exam_start`

**必选参数 :** `examType`

后续取题、提交及查询结果时使用本次考试的 `taskId`。

```rust
let query = Query::new().param("examType", "musicalStyleEnter");
let response = client.rep_ugc_exam_start(&query).await?;
```

### 云小编考试提交

**方法名 :** `rep_ugc_exam_submit`

**必选参数 :** `examType`、`taskId`、`questionId`、`answer`

使用当前考试的任务、题目标识和用户所选答案。

示例输入：`task_id`、`question_id`、`answer` 为 `&str`。

```rust
let query = Query::new()
    .param("examType", "musicalStyleEnter")
    .param("taskId", task_id)
    .param("questionId", question_id)
    .param("answer", answer);
let response = client.rep_ugc_exam_submit(&query).await?;
```

### 云小编领取一日会员

**方法名 :** `rep_ugc_user_collect_vip`

**可选参数 :** `activityId=5001`

```rust
let query = Query::new();
let response = client.rep_ugc_user_collect_vip(&query).await?;
```

### 云小编获取用户详情

**方法名 :** `rep_ugc_user_get`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.rep_ugc_user_get(&query).await?;
```

### 云小编每日签到

**方法名 :** `rep_ugc_user_sign`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.rep_ugc_user_sign(&query).await?;
```

### 云小编查询会员任务状态

**方法名 :** `rep_ugc_user_vip`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.rep_ugc_user_vip(&query).await?;
```

### 云小编获取任务

**方法名 :** `thinktank_audit_resource_detail`

**可选参数 :** `type=4`

```rust
let query = Query::new().param("type", "0");
let response = client.thinktank_audit_resource_detail(&query).await?;
```

### 云小编提交任务

**方法名 :** `thinktank_audit_resource_update`

**必选参数 :** `taskId`、`judgement`

**可选参数 :** `type=4`

传入 `thinktank_audit_resource_detail` 返回的任务 ID 和审核结果。

示例输入：`task_id`、`judgement` 为 `&str`。

```rust
let query = Query::new().param("taskId", task_id).param("judgement", judgement);
let response = client.thinktank_audit_resource_update(&query).await?;
```

### 专辑简要百科信息

**方法名 :** `ugc_album_get`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "168223858");
let response = client.ugc_album_get(&query).await?;
```

### 歌手简要百科信息

**方法名 :** `ugc_artist_get`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "15396");
let response = client.ugc_artist_get(&query).await?;
```

### 搜索歌手(百科)

**方法名 :** `ugc_artist_search`

**必选参数 :** `keyword`

**可选参数 :** `limit=40`

```rust
let query = Query::new().param("keyword", "sasakure");
let response = client.ugc_artist_search(&query).await?;
```

### 用户百科贡献内容

**方法名 :** `ugc_detail`

**可选参数 :** `auditStatus`、`limit=10`、`offset=0`、`order=desc`、`sortBy=createTime`、`type=1`

`type`、`auditStatus` 指定贡献类型和审核状态，`sortBy` 和 `order` 选择排序字段与顺序。

```rust
let query = Query::new().param("type", "1");
let response = client.ugc_detail(&query).await?;
```

### MV 简要百科信息

**方法名 :** `ugc_mv_get`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "14572641");
let response = client.ugc_mv_get(&query).await?;
```

### 歌曲简要百科信息

**方法名 :** `ugc_song_get`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "2058263032");
let response = client.ugc_song_get(&query).await?;
```

### 用户贡献条目、积分、云贝数量

**方法名 :** `ugc_user_devote`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.ugc_user_devote(&query).await?;
```

## 一起听

下列房间 ID、邀请人 ID、命令、播放状态、序号和版本均取自当前房间及客户端实际状态。不同房间不能共用这些参数。

### 接受一起听邀请

**方法名 :** `listentogether_accept`

**必选参数 :** `roomId`、`inviterId`

示例输入：`room_id`、`inviter_id` 为 `&str`。

```rust
let query = Query::new().param("roomId", room_id).param("inviterId", inviter_id);
let response = client.listentogether_accept(&query).await?;
```

### 结束一起听

**方法名 :** `listentogether_end`

**必选参数 :** `roomId`

示例输入：`room_id` 为 `&str`。

```rust
let query = Query::new().param("roomId", room_id);
let response = client.listentogether_end(&query).await?;
```

### 上报一起听心跳

**方法名 :** `listentogether_heatbeat`

**必选参数 :** `roomId`、`songId`、`playStatus`、`progress`

按房间当前状态上报。方法名拼作 `listentogether_heatbeat`。

示例输入：`room_id`、`play_status` 为 `&str`。

```rust
let query = Query::new()
    .param("roomId", room_id)
    .param("songId", "347230")
    .param("playStatus", play_status)
    .param("progress", "0");
let response = client.listentogether_heatbeat(&query).await?;
```

### 一起听播放命令

**方法名 :** `listentogether_play_command`

**必选参数 :** `roomId`、`commandType`、`playStatus`、`formerSongId`、`targetSongId`、`clientSeq`

**可选参数 :** `progress=0`

`commandType` 是播放命令，`formerSongId` 和 `targetSongId` 表示切换前后的歌曲，`clientSeq` 是客户端命令序号。

示例输入：`room_id`、`command_type`、`play_status`、`client_seq` 为 `&str`。

```rust
let query = Query::new()
    .param("roomId", room_id)
    .param("commandType", command_type)
    .param("playStatus", play_status)
    .param("formerSongId", "347230")
    .param("targetSongId", "186016")
    .param("clientSeq", client_seq)
    .param("progress", "0");
let response = client.listentogether_play_command(&query).await?;
```

### 检查一起听房间

**方法名 :** `listentogether_room_check`

**必选参数 :** `roomId`

示例输入：`room_id` 为 `&str`。

```rust
let query = Query::new().param("roomId", room_id);
let response = client.listentogether_room_check(&query).await?;
```

### 创建一起听房间

**方法名 :** `listentogether_room_create`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.listentogether_room_create(&query).await?;
```

### 一起听状态

**方法名 :** `listentogether_status`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.listentogether_status(&query).await?;
```

### 一起听同步列表命令

**方法名 :** `listentogether_sync_list_command`

**必选参数 :** `roomId`、`commandType`、`userId`、`version`、`randomList`、`displayList`

`displayList` 与 `randomList` 是逗号分隔的歌曲 ID 字符串，分别表示展示顺序和随机顺序。`userId` 与 `version` 用于同步版本。

示例输入：`room_id`、`command_type`、`user_id`、`version` 为 `&str`。

```rust
let query = Query::new()
    .param("roomId", room_id)
    .param("commandType", command_type)
    .param("userId", user_id)
    .param("version", version)
    .param("randomList", "347230,186016")
    .param("displayList", "186016,347230");
let response = client.listentogether_sync_list_command(&query).await?;
```

### 获取一起听同步播放列表

**方法名 :** `listentogether_sync_playlist_get`

**必选参数 :** `roomId`

示例输入：`room_id` 为 `&str`。

```rust
let query = Query::new().param("roomId", room_id);
let response = client.listentogether_sync_playlist_get(&query).await?;
```

## 广播电台

### 广播电台分类/地区信息

**方法名 :** `broadcast_category_region_get`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.broadcast_category_region_get(&query).await?;
```

### 广播电台我的收藏

**方法名 :** `broadcast_channel_collect_list`

**可选参数 :** `limit=99999`

```rust
let query = Query::new();
let response = client.broadcast_channel_collect_list(&query).await?;
```

### 广播电台信息

**方法名 :** `broadcast_channel_currentinfo`

**必选参数 :** `id`

```rust
let query = Query::new().param("id", "5");
let response = client.broadcast_channel_currentinfo(&query).await?;
```

### 分页查询广播电台

**方法名 :** `broadcast_channel_list`

**可选参数 :** `categoryId=0`、`regionId=0`、`limit=20`、`lastId=0`、`score=-1`

用 `categoryId` 和 `regionId` 筛选。翻页时传上次返回的 `lastId` 和 `score`。

```rust
let query = Query::new();
let response = client.broadcast_channel_list(&query).await?;
```

### 收藏或取消收藏广播电台

**方法名 :** `broadcast_sub`

**必选参数 :** `id`、`t`

`t=1` 收藏或订阅，`t=0` 取消。缺失、空串或其他值在请求前返回 `InvalidParam`。

```rust
let query = Query::new().param("id", "5").param("t", "1");
let response = client.broadcast_sub(&query).await?;
```

## 助眠解压

### 助眠解压 - 获取标签下资源列表

**方法名 :** `sati_resource_list`

**必选参数 :** `tag`

示例输入：`tag_id` 为 `&str`。

```rust
let query = Query::new().param("tag", tag_id);
let response = client.sati_resource_list(&query).await?;
```

### 助眠解压 - 查看同类推荐

**方法名 :** `sati_resource_list_more`

**必选参数 :** `id`

示例输入：`resource_id` 为 `&str`。

```rust
let query = Query::new().param("id", resource_id);
let response = client.sati_resource_list_more(&query).await?;
```

### 收藏或取消收藏助眠资源

**方法名 :** `sati_resource_sub`

**必选参数 :** `id`

**可选参数 :** `cancel=false`

省略 `cancel` 时提交布尔值 `false`，传入非空字符串则按原值发送。

示例输入：`resource_id` 为 `&str`。

```rust
let query = Query::new().param("id", resource_id);
let response = client.sati_resource_sub(&query).await?;
```

### 助眠解压 - 收藏列表

**方法名 :** `sati_resource_sub_list`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.sati_resource_sub_list(&query).await?;
```

### 助眠解压 - 标签列表

**方法名 :** `sati_tag_list`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.sati_tag_list(&query).await?;
```

### 助眠解压 - 特定时间场景下的推荐资源

**方法名 :** `sati_timescene_resources_get`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.sati_timescene_resources_get(&query).await?;
```

## 首页与其他

### 首页 Banner

**方法名 :** `banner`

**可选参数 :** `type=0`

`type`：`0` PC、`1` Android、`2` iPhone、`3` iPad。

```rust
let query = Query::new().param("type", "2");
let response = client.banner(&query).await?;
```

### 首页轮播（v3）

**方法名 :** `banner_v3`

**可选参数 :** `clientType=android`

```rust
let query = Query::new().param("clientType", "android");
let response = client.banner_v3(&query).await?;
```

### 国家编码列表

**方法名 :** `countries_code_list`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.countries_code_list(&query).await?;
```

### 多级行政区划数据获取接口

**方法名 :** `lbs_city_code`

**可选参数 :** `bizCode`

示例输入：`biz_code` 为 `&str`。

```rust
let query = Query::new().param("bizCode", biz_code);
let response = client.lbs_city_code(&query).await?;
```

### 音乐日历

**方法名 :** `calendar`

**可选参数 :** `startTime=当前毫秒时间戳`、`endTime=当前毫秒时间戳`

起止时间均为毫秒时间戳，缺省时分别使用同一当前时间。

```rust
let query = Query::new()
    .param("startTime", "1606752000000")
    .param("endTime", "1609430399999");
let response = client.calendar(&query).await?;
```

### 发现页内容区块

**方法名 :** `homepage_block_page`

**可选参数 :** `refresh=false`、`cursor`

```rust
let query = Query::new();
let response = client.homepage_block_page(&query).await?;
```

### 首页圆形图标入口列表

**方法名 :** `homepage_dragon_ball`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.homepage_dragon_ball(&query).await?;
```

### 云村星评馆 - 简要评论

**方法名 :** `starpick_comments_summary`

无需额外的 `Query` 业务参数。

```rust
let query = Query::new();
let response = client.starpick_comments_summary(&query).await?;
```

## 通用请求与本地工具

### 通用 API 请求

**方法名 :** `api`

**必选参数 :** `uri`

**可选参数 :** `data={}`、`crypto=eapi`

`uri` 必须形如 `/api/<endpoint>`；`data` 是 JSON 对象的字符串。非法 JSON 返回 `Json`，非对象或非法路径返回 `InvalidParam`。`crypto` 可选 `eapi`、`weapi`、`linuxapi`、`xeapi`、`api`（明文），未知值使用 eapi。

```rust
let query = Query::new()
    .param("uri", "/api/search/get")
    .param("data", r#"{"s":"海阔天空","type":1,"limit":5,"offset":0}"#)
    .param("crypto", "eapi");
let response = client.api(&query).await?;
```

### 批量请求接口

**方法名 :** `batch`

**必选参数 :** `/api/<endpoint>`

每个子请求以 `/api/` 开头的路径作参数名，值是子请求的 JSON 字符串。其他键不参与批量提交。外层成功不代表每个子请求成功。

```rust
let query = Query::new().param("/api/v6/playlist/detail", r#"{"id":24381616,"s":8,"n":100}"#);
let response = client.batch(&query).await?;
```

### 日志上报

**方法名 :** `weblog`

**必选参数 :** `data`

`data` 为实际日志的 JSON 对象字符串。缺失或 JSON 解析失败时提交空对象。需要上报播放记录时可直接使用 `scrobble`。

示例输入：`log_object_json` 为 `&str`。

```rust
let query = Query::new().param("data", log_object_json);
let response = client.weblog(&query).await?;
```

### 获取本地 crate 版本

**方法名 :** `inner_version`

**签名 :** `pub async fn inner_version(&self) -> Result<ApiResponse>`

本地返回 `body.data.version`（编译时的 crate 版本），不接受 `Query`。

```rust
let response = client.inner_version().await?;
let version = response.body["data"]["version"].as_str();
```

### 在本地解密 EAPI 数据

**方法名 :** `eapi_decrypt`

**签名 :** `pub fn eapi_decrypt(&self, query: &Query) -> Result<ApiResponse>`

**必选参数 :** `hexString`

**可选参数 :** `isReq=true`

这是同步的本地方法，不用 `.await`。`hexString` 是十六进制数据，可包含空格。仅 `isReq=false` 解密响应；默认解密请求，`body.data` 中包含 `url` 与 `body`。缺少 `hexString` 时返回 `Ok` 且 `status=400`。

示例输入：`encrypted_hex` 为 `&str`。

```rust
let query = Query::new().param("hexString", encrypted_hex).param("isReq", "true");
let response = client.eapi_decrypt(&query)?;
```

项目来源与许可见[致谢](../ACKNOWLEDGEMENTS_zh.md)和 [MIT 许可证](../LICENSE)。
