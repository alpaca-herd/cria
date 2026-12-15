//! 协议准备：确定本次请求的上下文，编码请求并选择回包解码方式。
use super::session::RequestScope;
use super::{ApiClient, CryptoType, RequestOption, api_endpoint, header_value};
use crate::crypto;
use crate::error::{NcmError, Result};
use crate::util::config::{
    API_DOMAIN, DOMAIN, EAPI_DOMAIN, ENCRYPT, ENCRYPT_RESPONSE, OSX_EAPI_USER_AGENT, WEB_REFERER,
    XEAPI_DEFAULT_APPVER, XEAPI_DEFAULT_OSVER, XEAPI_DOMAIN, XEAPI_USER_AGENT, choose_user_agent,
    get_os_config,
};
use crate::util::cookie::cookie_obj_to_string;
use crate::util::device::{generate_wnmcid, random_hex};
use crate::util::ip::generate_random_chinese_ip;
use http::header::{COOKIE, HeaderMap, HeaderValue, REFERER, USER_AGENT};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;

/// WNMCID：上游每个进程生成一次，与账号和设备无关，保持进程级。
static WNMCID: LazyLock<String> = LazyLock::new(generate_wnmcid);

pub(super) enum Decoder {
    Gateway(bool),
    Xeapi,
}

pub(super) struct PreparedRequest {
    pub request: cyper::RequestBuilder,
    pub scope: RequestScope,
    pub decoder: Decoder,
}

impl ApiClient {
    pub(super) async fn prepare(
        &self,
        uri: &str,
        data: Value,
        mut options: RequestOption,
        mut headers: HeaderMap,
    ) -> Result<PreparedRequest> {
        let endpoint = api_endpoint(uri)?;
        if !data.is_object() {
            return Err(NcmError::InvalidParam(
                "API request data must be a JSON object".to_string(),
            ));
        }
        if options.crypto == CryptoType::Eapi && !ENCRYPT {
            options.crypto = CryptoType::Api;
        }
        let (mut cookie_map, scope) =
            self.shared
                .begin(&options, &self.device_id, self.operation_epoch)?;
        let crypto_type = options.crypto;
        // weapi 下面会换成自己的 Referer；其余加密方式沿用网页端 Referer。
        headers.insert(REFERER, HeaderValue::from_static(WEB_REFERER));
        // 上游每次实时获取、不缓存；获取失败时与上游一致发送空 token
        let anti_cheat_token = if options.check_token {
            Some(self.anti_cheat_token().await)
        } else {
            None
        };

        // IP 伪装
        let ip = options.real_ip.take().or_else(|| {
            if options.random_cn_ip {
                Some(generate_random_chinese_ip())
            } else {
                None
            }
        });

        if let Some(ref ip) = ip
            && let (Ok(real_ip), Ok(fwd)) = (HeaderValue::from_str(ip), HeaderValue::from_str(ip))
        {
            headers.insert("X-Real-IP", real_ip);
            headers.insert("X-Forwarded-For", fwd);
        }

        self.complete_cookies(&mut cookie_map);
        if matches!(crypto_type, CryptoType::Weapi | CryptoType::Linuxapi) {
            headers.insert(COOKIE, header_value(&cookie_obj_to_string(&cookie_map)));
        }
        // 与上游一致：所有加密方式都带 e_r；只有 eapi/weapi 的回包会按 e_r 加密。
        let mut data = data;
        let e_r = options
            .e_r
            .or_else(|| data.get("e_r").and_then(Value::as_bool))
            .unwrap_or(ENCRYPT_RESPONSE);
        data["e_r"] = Value::Bool(e_r);
        let encrypted_response = matches!(crypto_type, CryptoType::Eapi | CryptoType::Weapi) && e_r;
        let decoder = if crypto_type == CryptoType::Xeapi {
            Decoder::Xeapi
        } else {
            Decoder::Gateway(encrypted_response)
        };
        let url: String;
        let encrypt_data: HashMap<String, String>;
        let domain = options.domain.as_deref().unwrap_or("");

        let csrf_token = cookie_map.get("__csrf").cloned().unwrap_or_default();

        match crypto_type {
            CryptoType::Weapi => {
                let ref_domain = if domain.is_empty() { DOMAIN } else { domain };
                headers.insert(REFERER, header_value(ref_domain));
                let ua = options
                    .ua
                    .as_deref()
                    .unwrap_or_else(|| choose_user_agent("weapi", "pc"));
                headers.insert(USER_AGENT, header_value(ua));
                if let Some(token) = &anti_cheat_token {
                    headers.insert("X-antiCheatToken", header_value(token));
                }

                data["csrf_token"] = Value::String(csrf_token);
                encrypt_data = crypto::weapi(&data);
                url = format!("{}/weapi/{}", ref_domain, endpoint);
            }
            CryptoType::Linuxapi => {
                let ua = options
                    .ua
                    .as_deref()
                    .unwrap_or_else(|| choose_user_agent("linuxapi", "linux"));
                headers.insert(USER_AGENT, header_value(ua));

                let ref_domain = if domain.is_empty() { DOMAIN } else { domain };
                let linux_data = serde_json::json!({
                    "method": "POST",
                    "url": format!("{}{}", ref_domain, uri),
                    "params": data,
                });
                encrypt_data = crypto::linuxapi(&linux_data);
                url = format!("{}/api/linux/forward", ref_domain);
            }
            CryptoType::Xeapi => {
                let slot = scope
                    .registration
                    .as_ref()
                    .expect("xeapi request binds a device");
                let device_id = &slot.device;
                // 等待其他克隆初始化也消耗本次调用自己的注册期限。取消等待者不取消持有者。
                let public_key = compio::time::timeout(
                    self.timeout,
                    slot.key.get_or_try_init(|| self.register_key(device_id)),
                )
                .await
                .map_err(|_| NcmError::Timeout {
                    timeout: self.timeout,
                })??;

                // xeapi 只认安卓客户端身份：非安卓 cookie 换成上游的默认安卓版本。
                let is_android = cookie_map.get("os").map(String::as_str) == Some("android");
                let android_value = |key: &str, fallback: &str| {
                    is_android
                        .then(|| cookie_map.get(key).filter(|value| !value.is_empty()))
                        .flatten()
                        .cloned()
                        .unwrap_or_else(|| fallback.to_string())
                };
                let appver = android_value("appver", XEAPI_DEFAULT_APPVER);
                let osver = android_value("osver", XEAPI_DEFAULT_OSVER);
                let buildver = cookie_map.get("buildver").cloned().unwrap_or_else(|| {
                    chrono::Utc::now().timestamp_millis().to_string()[..10].to_string()
                });
                let s_device_id = cookie_map
                    .get("sDeviceId")
                    .cloned()
                    .unwrap_or_else(|| device_id.to_owned());

                let ua = options.ua.as_deref().unwrap_or(XEAPI_USER_AGENT);
                headers.insert(USER_AGENT, header_value(ua));
                headers.insert("X-Client-Enc-State", HeaderValue::from_static("ENCRYPTED"));
                headers.insert("x-aeapi", HeaderValue::from_static("true"));
                headers.insert("x-deviceid", header_value(device_id));
                headers.insert("x-os", HeaderValue::from_static("android"));
                headers.insert("x-osver", header_value(&osver));
                headers.insert("x-appver", header_value(&appver));
                headers.insert("x-sdeviceid", header_value(&s_device_id));
                headers.insert("x-buildver", header_value(&buildver));
                if let Some(music_u) = cookie_map.get("MUSIC_U") {
                    headers.insert("x-music-u", header_value(music_u));
                }
                if let Some(token) = &anti_cheat_token {
                    headers.insert("X-antiCheatToken", header_value(token));
                }

                let mut xeapi_cookie = cookie_map;
                xeapi_cookie.insert("os".to_string(), "android".to_string());
                xeapi_cookie.insert("osver".to_string(), osver);
                xeapi_cookie.insert("appver".to_string(), appver);
                xeapi_cookie.insert("buildver".to_string(), buildver);
                xeapi_cookie.insert("sDeviceId".to_string(), s_device_id);
                headers.insert(COOKIE, header_value(&cookie_obj_to_string(&xeapi_cookie)));
                encrypt_data = crypto::xeapi(&data, public_key, scope.session(), "android")?;

                let xeapi_domain = if domain.is_empty() {
                    XEAPI_DOMAIN
                } else {
                    domain
                };
                url = format!("{}/xeapi/{}", xeapi_domain, endpoint);
            }
            CryptoType::Eapi | CryptoType::Api => {
                let header_map =
                    gateway_headers(&mut cookie_map, &crypto_type, csrf_token, anti_cheat_token);
                headers.insert(COOKIE, header_value(&cookie_obj_to_string(&header_map)));
                let ua = options.ua.as_deref().unwrap_or_else(|| {
                    if cookie_map.get("os").map(String::as_str) == Some("osx") {
                        OSX_EAPI_USER_AGENT
                    } else {
                        choose_user_agent("api", "iphone")
                    }
                });
                headers.insert(USER_AGENT, header_value(ua));

                if crypto_type == CryptoType::Eapi {
                    // 注入 header
                    let header_value = serde_json::to_value(header_map)?;
                    data["header"] = header_value;

                    let eapi_domain = if domain.is_empty() {
                        EAPI_DOMAIN
                    } else {
                        domain
                    };
                    encrypt_data = crypto::eapi(uri, &data);
                    url = format!("{}/eapi/{}", eapi_domain, endpoint);
                } else {
                    let Value::Object(map) = data else {
                        unreachable!("validated object payload")
                    };
                    encrypt_data = map
                        .into_iter()
                        .map(|(key, value)| {
                            let text = match value {
                                Value::String(text) => text,
                                other => other.to_string(),
                            };
                            (key, text)
                        })
                        .collect();
                    let api_domain = if domain.is_empty() {
                        API_DOMAIN
                    } else {
                        domain
                    };
                    url = format!("{}{}", api_domain, uri);
                }
            }
        }

        // 构造 POST body
        let body = serde_urlencoded::to_string(&encrypt_data)
            .map_err(|e| NcmError::Unknown(e.to_string()))?;

        // 设置 Content-Type
        let content_type = if crypto_type == CryptoType::Xeapi {
            "application/x-www-form-urlencoded;charset=utf-8"
        } else {
            "application/x-www-form-urlencoded"
        };
        headers.insert(
            http::header::CONTENT_TYPE,
            HeaderValue::from_static(content_type),
        );
        Ok(PreparedRequest {
            request: self.client.post(url)?.headers(headers).body(body),
            scope,
            decoder,
        })
    }

    fn complete_cookies(&self, cookie_map: &mut HashMap<String, String>) {
        // 注入必要的 cookie 字段
        let os = get_os_config(cookie_map.get("os").map(|s| s.as_str()).unwrap_or("pc"));

        cookie_map
            .entry("__remember_me".to_string())
            .or_insert_with(|| "true".to_string());
        cookie_map
            .entry("ntes_kaola_ad".to_string())
            .or_insert_with(|| "1".to_string());
        if !cookie_map.contains_key("_ntes_nnid") || !cookie_map.contains_key("_ntes_nuid") {
            let nuid = random_hex(32);
            cookie_map
                .entry("_ntes_nnid".into())
                .or_insert_with(|| format!("{},{}", nuid, chrono::Utc::now().timestamp_millis()));
            cookie_map.entry("_ntes_nuid".into()).or_insert(nuid);
        }
        cookie_map
            .entry("WNMCID".to_string())
            .or_insert_with(|| WNMCID.clone());
        cookie_map
            .entry("WEVNSM".to_string())
            .or_insert_with(|| "1.0.0".to_string());
        cookie_map
            .entry("osver".to_string())
            .or_insert_with(|| os.osver.to_string());
        cookie_map
            .entry("deviceId".to_string())
            .or_insert_with(|| self.device_id.clone());
        cookie_map
            .entry("os".to_string())
            .or_insert_with(|| os.os.to_string());
        cookie_map
            .entry("channel".to_string())
            .or_insert_with(|| os.channel.to_string());
        cookie_map
            .entry("appver".to_string())
            .or_insert_with(|| os.appver.to_string());
        // 未登录时注入匿名 token
        if !cookie_map.contains_key("MUSIC_U")
            && let Some(ref token) = self.anonymous_token
        {
            cookie_map
                .entry("MUSIC_A".to_string())
                .or_insert_with(|| token.clone());
        }
    }
}

fn gateway_headers(
    cookies: &mut HashMap<String, String>,
    crypto: &CryptoType,
    csrf: String,
    token: Option<String>,
) -> HashMap<String, String> {
    let now = chrono::Utc::now();
    let mut headers = HashMap::with_capacity(15);
    for (name, fallback) in [
        ("osver", ""),
        ("deviceId", ""),
        ("appver", ""),
        ("versioncode", "140"),
        ("mobilename", ""),
        ("resolution", "1920x1080"),
        ("channel", ""),
    ] {
        headers.insert(
            name.to_owned(),
            cookies.remove(name).unwrap_or_else(|| fallback.to_owned()),
        );
    }
    headers.insert("os".into(), cookies.get("os").cloned().unwrap_or_default());
    headers.insert(
        "buildver".into(),
        cookies
            .remove("buildver")
            .unwrap_or_else(|| now.timestamp().to_string()),
    );
    headers.insert("__csrf".into(), csrf);
    headers.insert(
        "requestId".into(),
        format!(
            "{}_{:04}",
            now.timestamp_millis(),
            rand::random::<u16>() % 1000
        ),
    );
    if let Some(token) = token {
        headers.insert("X-antiCheatToken".into(), token);
    }
    for name in ["MUSIC_U", "MUSIC_A", "NMTID"] {
        if (name != "NMTID" || *crypto == CryptoType::Eapi)
            && let Some(value) = cookies.remove(name)
        {
            headers.insert(name.into(), value);
        }
    }
    headers
}
