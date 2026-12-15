//! Cookie、设备注册和服务端会话的生命周期。同步锁只保护快照与提交。
use super::{CryptoType, RequestOption};
use crate::crypto::XeapiPublicKey;
use crate::util::cookie::{CookieJar, cookie_to_json};
use crate::util::device::random_hex;
use async_lock::OnceCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

const PROBES: u8 = 3;

pub(super) struct Registration {
    pub device: String,
    pub key: OnceCell<XeapiPublicKey>,
}

impl Registration {
    fn new(device: &str) -> Arc<Self> {
        Arc::new(Self {
            device: device.to_owned(),
            key: OnceCell::new(),
        })
    }
}

type SessionKey = (String, String);

#[derive(Default)]
struct State {
    jar: CookieJar,
    probes: u8,
    registration: Option<Arc<Registration>>,
    session: Option<Arc<SessionKey>>,
}

#[derive(Default)]
pub(super) struct SharedState(Mutex<State>);

impl std::fmt::Debug for SharedState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = self.lock();
        f.debug_struct("SharedState")
            .field("cookies", &state.jar)
            .field(
                "xeapi_registered",
                &state
                    .registration
                    .as_ref()
                    .is_some_and(|r| r.key.get().is_some()),
            )
            .finish()
    }
}

/// 在第一次 await 前绑定。临时 cookie 没有回写代次和客户端会话。
pub(super) struct RequestScope {
    epoch: Option<u64>,
    probe: bool,
    pub registration: Option<Arc<Registration>>,
    session: Option<Arc<SessionKey>>,
}

impl RequestScope {
    pub fn session(&self) -> Option<(&str, &str)> {
        self.session
            .as_deref()
            .map(|(id, key)| (id.as_str(), key.as_str()))
    }
}

pub(super) fn fallback_nmtid() -> String {
    format!("00O{}", random_hex(19))
}

impl SharedState {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|poison| poison.into_inner())
    }

    pub fn replace(&self, cookie: &str) {
        let mut state = self.lock();
        state.jar.replace(cookie);
        state.probes = 0;
        state.session = None;
        // 注册公钥只绑定设备；换账号无须重复注册。
    }

    pub fn cookie(&self) -> Option<String> {
        let state = self.lock();
        (!state.jar.is_empty()).then(|| state.jar.header())
    }

    pub fn value(&self, name: &str) -> Option<String> {
        self.lock().jar.get(name).map(str::to_owned)
    }

    pub fn begin(
        &self,
        options: &RequestOption,
        device: &str,
    ) -> (HashMap<String, String>, RequestScope) {
        let mut state = options.cookie.is_none().then(|| self.lock());
        let mut cookies = match &state {
            Some(state) => state.jar.snapshot(),
            None => cookie_to_json(options.cookie.as_deref().unwrap_or_default()),
        };
        for &(key, value) in &options.cookie_overrides {
            cookies.insert(key.to_owned(), value.to_owned());
        }
        if cookies.get("NMTID").is_some_and(String::is_empty) {
            cookies.remove("NMTID");
        }
        let probe = !cookies.contains_key("NMTID")
            && options.crypto == CryptoType::Eapi
            && state.as_ref().is_some_and(|s| s.probes < PROBES);
        if !probe
            && (state.is_some() || options.crypto != CryptoType::Eapi)
            && !cookies.contains_key("NMTID")
        {
            cookies.insert("NMTID".into(), fallback_nmtid());
        }
        let registration = (options.crypto == CryptoType::Xeapi).then(|| {
            let device = cookies.get("deviceId").map_or(device, String::as_str);
            let Some(state) = &mut state else {
                return Registration::new(device);
            };
            if let Some(slot) = &state.registration
                && slot.device == device
            {
                return Arc::clone(slot);
            }
            let slot = Registration::new(device);
            state.registration = Some(Arc::clone(&slot));
            state.session = None;
            slot
        });
        let session = registration
            .as_ref()
            .and_then(|_| state.as_ref()?.session.clone());
        let epoch = state.as_ref().map(|s| s.jar.epoch());
        (
            cookies,
            RequestScope {
                epoch,
                probe,
                registration,
                session,
            },
        )
    }

    pub fn commit(
        &self,
        scope: &RequestScope,
        status: i64,
        cookies: &[String],
        session: Option<SessionKey>,
    ) {
        let Some(epoch) = scope.epoch else {
            return;
        };
        if !scope.probe && cookies.is_empty() && session.is_none() {
            return;
        }
        let mut state = self.lock();
        if state.jar.epoch() != epoch {
            return;
        }
        if scope.probe && (200..300).contains(&status) {
            state.probes = (state.probes + 1).min(PROBES);
        }
        for cookie in cookies {
            state.jar.apply_set_cookie(cookie);
        }
        if let (Some(key), Some(current), Some(request)) =
            (session, &state.registration, &scope.registration)
            && Arc::ptr_eq(current, request)
            && (200..300).contains(&status)
        {
            state.session = Some(Arc::new(key));
        }
    }
}

#[cfg(test)]
mod tests;
