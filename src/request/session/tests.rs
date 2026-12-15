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
    let (original, old) = shared.begin(&xeapi(), "a");
    shared.replace("owner=new");
    shared.commit(
        &old,
        200,
        &["owner=stale".into()],
        Some(("previous".into(), "key".into())),
    );
    let (current, fresh) = shared.begin(&xeapi(), "a");
    assert_eq!(original["owner"], "old");
    assert_eq!(current["owner"], "new");
    assert_eq!(fresh.session(), None);
    shared.commit(&fresh, 200, &[], Some(("current".into(), "key".into())));
    assert_eq!(
        shared.begin(&xeapi(), "a").1.session(),
        Some(("current", "key"))
    );
    let (_, other) = shared.begin(&xeapi(), "b");
    assert_eq!(other.session(), None);
    shared.commit(&fresh, 200, &[], Some(("late".into(), "key".into())));
    assert_eq!(shared.begin(&xeapi(), "b").1.session(), None);
}

#[test]
fn explicit_cookie_does_not_consume_or_replace_a_shared_session() {
    let shared = SharedState::default();
    let (_, initial) = shared.begin(&xeapi(), "a");
    shared.commit(
        &initial,
        200,
        &["a=1".into()],
        Some(("client".into(), "key".into())),
    );
    let mut options = xeapi();
    options.cookie = Some("other=2".into());
    let (map, temp) = shared.begin(&options, "a");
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
        shared.begin(&xeapi(), "a").1.session(),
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
    let first = client.shared.begin(&xeapi(), "a").1.registration.unwrap();
    let second = clone.shared.begin(&xeapi(), "a").1.registration.unwrap();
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
