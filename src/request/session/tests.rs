use super::SharedState;
use crate::crypto::XeapiPublicKey;
use crate::request::{CryptoType, RequestOption};
use std::cell::Cell;
use std::future::{Future, pending};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

fn xeapi() -> RequestOption {
    RequestOption {
        crypto: CryptoType::Xeapi,
        ..Default::default()
    }
}

#[test]
fn stale_device_and_account_results_cannot_restore_previous_session() {
    let shared = SharedState::default();
    shared.replace("owner=old");
    let (original, old) = shared.begin(&xeapi(), "a", None).unwrap();
    shared.replace("owner=new");
    shared.commit(
        &old,
        200,
        &["owner=stale".into()],
        Some(("previous".into(), "key".into())),
    );
    let (current, fresh) = shared.begin(&xeapi(), "a", None).unwrap();
    assert_eq!(original["owner"], "old");
    assert_eq!(current["owner"], "new");
    assert_eq!(fresh.session(), None);
    shared.commit(&fresh, 200, &[], Some(("current".into(), "key".into())));
    assert_eq!(
        shared.begin(&xeapi(), "a", None).unwrap().1.session(),
        Some(("current", "key"))
    );
    let (_, other) = shared.begin(&xeapi(), "b", None).unwrap();
    assert_eq!(other.session(), None);
    shared.commit(&fresh, 200, &[], Some(("late".into(), "key".into())));
    assert_eq!(shared.begin(&xeapi(), "b", None).unwrap().1.session(), None);
}

#[test]
fn login_cookie_replacement_and_expiry_invalidate_pending_writes_and_negotiated_state() {
    let shared = SharedState::default();
    shared.replace("MUSIC_U=first");
    let (_, old) = shared.begin(&xeapi(), "device", None).unwrap();
    let epoch = shared.epoch();
    shared.commit(
        &old,
        200,
        &["MUSIC_U=first; Path=/".into(), "ordinary=new".into()],
        Some(("session".into(), "key".into())),
    );
    assert_eq!(shared.epoch(), epoch);
    assert!(
        shared
            .begin(&xeapi(), "device", Some(epoch))
            .unwrap()
            .1
            .session()
            .is_some()
    );
    shared.commit(
        &old,
        200,
        &["MUSIC_U=second".into(), "ordinary=updated".into()],
        Some(("old".into(), "key".into())),
    );
    assert!(shared.begin(&xeapi(), "device", Some(epoch)).is_err());
    shared.commit(&old, 200, &["MUSIC_U=late".into()], None);
    assert_eq!(shared.value("MUSIC_U").as_deref(), Some("second"));
    assert_eq!(shared.value("ordinary").as_deref(), Some("updated"));
    let (_, fresh) = shared.begin(&xeapi(), "device", None).unwrap();
    assert!(fresh.session().is_none());
    let epoch = shared.epoch();
    shared.commit(&fresh, 200, &["MUSIC_U=; Max-Age=0".into()], None);
    assert!(shared.value("MUSIC_U").is_none());
    assert!(shared.begin(&xeapi(), "device", Some(epoch)).is_err());
}

#[test]
fn explicit_cookie_does_not_consume_or_replace_a_shared_session() {
    let shared = SharedState::default();
    let (_, initial) = shared.begin(&xeapi(), "a", None).unwrap();
    shared.commit(
        &initial,
        200,
        &["a=1".into()],
        Some(("client".into(), "key".into())),
    );
    let mut options = xeapi();
    options.cookie = Some("other=2".into());
    let (map, temp) = shared.begin(&options, "a", None).unwrap();
    assert!(!map.contains_key("a"));
    assert_eq!(temp.session(), None);
    shared.commit(
        &temp,
        200,
        &["a=3".into()],
        Some(("temporary".into(), "key".into())),
    );
    assert_eq!(shared.cookie().as_deref(), Some("a=1"));
    assert_eq!(
        shared.begin(&xeapi(), "a", None).unwrap().1.session(),
        Some(("client", "key"))
    );
}

fn key() -> XeapiPublicKey {
    XeapiPublicKey {
        public_key: [0; 32],
        version: "version".into(),
        sk: String::new(),
    }
}

#[compio::test]
async fn concurrent_first_use_shares_registration_and_recovers_after_failure_or_cancel() {
    let (client, _) = crate::test_http::serve(vec![]);
    let clone = client.clone();
    let first = client
        .shared
        .begin(&xeapi(), "a", None)
        .unwrap()
        .1
        .registration
        .unwrap();
    let second = clone
        .shared
        .begin(&xeapi(), "a", None)
        .unwrap()
        .1
        .registration
        .unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    let failure = first.key.get_or_try_init(|| async { Err("failed") }).await;
    assert_eq!(failure.unwrap_err(), "failed");
    let mut cx = Context::from_waker(Waker::noop());
    let starts = Cell::new(0);
    let initialize = || async {
        starts.set(starts.get() + 1);
        Ok::<_, ()>(key())
    };
    let mut waiting = pin!(second.key.get_or_try_init(initialize));
    {
        let mut cancelled = pin!(
            first
                .key
                .get_or_try_init(pending::<Result<XeapiPublicKey, ()>>)
        );
        assert!(matches!(cancelled.as_mut().poll(&mut cx), Poll::Pending));
        assert!(matches!(waiting.as_mut().poll(&mut cx), Poll::Pending));
        assert_eq!(starts.get(), 0);
    }
    assert_eq!(waiting.await.unwrap().version, "version");
    assert_eq!(
        first.key.get_or_try_init(initialize).await.unwrap().version,
        "version"
    );
    assert_eq!(starts.get(), 1);
}

#[test]
fn registration_is_reused_without_reusing_a_private_or_previous_device_session() {
    let shared = SharedState::default();
    let (_, a) = shared.begin(&xeapi(), "a", None).unwrap();
    shared.commit(&a, 200, &[], Some(("shared".into(), "k".into())));
    let private = RequestOption {
        cookie: Some("deviceId=a; owner=other".into()),
        ..xeapi()
    };
    let (_, temp) = shared.begin(&private, "b", None).unwrap();
    assert!(Arc::ptr_eq(
        a.registration.as_ref().unwrap(),
        temp.registration.as_ref().unwrap()
    ));
    assert!(temp.session().is_none());
    let (_, b) = shared.begin(&xeapi(), "b", None).unwrap();
    let (_, next) = shared.begin(&xeapi(), "a", None).unwrap();
    assert!(!Arc::ptr_eq(
        b.registration.as_ref().unwrap(),
        next.registration.as_ref().unwrap()
    ));
    assert!(Arc::ptr_eq(
        a.registration.as_ref().unwrap(),
        next.registration.as_ref().unwrap()
    ));
    shared.commit(&a, 200, &[], Some(("late".into(), "k".into())));
    assert!(
        shared
            .begin(&xeapi(), "a", None)
            .unwrap()
            .1
            .session()
            .is_none()
    );
    for n in 0..32 {
        shared
            .begin(&xeapi(), &format!("device-{n}"), None)
            .unwrap();
    }
    assert!(shared.lock().registrations.len() <= super::CACHED_DEVICES);
}

#[compio::test]
async fn waiting_for_another_clones_registration_has_its_own_deadline() {
    use std::time::Duration;
    let (owner, server) = crate::test_http::serve(vec![]);
    let mut waiter = owner.clone();
    let deadline = Duration::from_millis(25);
    waiter.set_timeout(deadline);
    let slot = owner
        .shared
        .begin(&xeapi(), owner.device_id(), None)
        .unwrap()
        .1
        .registration
        .unwrap();
    let finish = Cell::new(false);
    let mut init = pin!(slot.key.get_or_try_init(|| std::future::poll_fn(|_| {
        if finish.get() {
            Poll::Ready(Ok::<_, ()>(key()))
        } else {
            Poll::Pending
        }
    })));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(init.as_mut().poll(&mut cx).is_pending());
    let result = compio::time::timeout(
        Duration::from_secs(2),
        waiter.request("/api/test", serde_json::json!({}), xeapi()),
    )
    .await
    .expect("must not wait for owner");
    assert!(matches!(result,Err(crate::NcmError::Timeout {timeout}) if timeout==deadline));
    finish.set(true);
    assert_eq!(init.await.unwrap().version, "version");
    assert_eq!(slot.key.get().unwrap().version, "version");
    assert!(server.join().unwrap().is_empty());
}
