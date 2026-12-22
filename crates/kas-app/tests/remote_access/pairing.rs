//! Pairing code rules.

use crate::support::{Fx, client, fx, pair};
use kas_app::PairError;
use kas_domain::{ClientKey, DevicePermission};
use std::time::Duration;

#[tokio::test]
async fn normalized_input_pairs_and_code_is_single_use() {
    let fx = fx();
    let (_, key) = client(1);
    let created = fx.service.create_code(DevicePermission::ViewOnly, None);
    let lowered = created.code.to_lowercase().replace('-', " ");
    let accepted = fx
        .service
        .pair(&lowered, key, "laptop")
        .await
        .expect("pair");
    assert_eq!(accepted.permission, DevicePermission::ViewOnly);
    assert_eq!(accepted.daemon_name, "vps");
    assert_eq!(accepted.daemon_key, fx.service.daemon_key());
    let (_, other) = client(2);
    let again = fx.service.pair(&created.code, other, "phone").await;
    assert!(matches!(again, Err(PairError::Unauthorized)));
    let stored = fx.service.list_clients().await.expect("list");
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].permission(), DevicePermission::ViewOnly);
}

#[tokio::test]
async fn code_label_overrides_client_name() {
    let fx = fx();
    let (_, key) = client(1);
    let created = fx
        .service
        .create_code(DevicePermission::Full, Some("work".into()));
    fx.service
        .pair(&created.code, key, "laptop")
        .await
        .expect("pair");
    assert_eq!(
        fx.service.list_clients().await.expect("list")[0].name(),
        "work"
    );
}

#[tokio::test]
async fn expired_code_is_rejected() {
    let (fx, key, code) = with_code();
    fx.clock.advance(Duration::from_secs(10 * 60 + 1));
    assert_pair_rejected(&fx, key, &code).await;
}

#[tokio::test]
async fn five_failures_invalidate_the_code() {
    let (fx, key, code) = with_code();
    wrong_codes(&fx, key, 5).await;
    assert_pair_rejected(&fx, key, &code).await;
}

#[tokio::test]
async fn four_failures_still_allow_the_right_code() {
    let (fx, key, code) = with_code();
    wrong_codes(&fx, key, 4).await;
    fx.service.pair(&code, key, "laptop").await.expect("pair");
}

#[tokio::test]
async fn twenty_failures_per_hour_rate_limit_without_checking_the_code() {
    let fx = fx();
    let (_, key) = client(1);
    for _ in 0..20 {
        let _ = fx.service.pair("ZZZZZ-ZZZZZ", key, "laptop").await;
    }
    let created = fx.service.create_code(DevicePermission::Full, None);
    let result = fx.service.pair(&created.code, key, "laptop").await;
    assert!(matches!(result, Err(PairError::RateLimited)));
    fx.clock.advance(Duration::from_secs(3601));
    let created = fx.service.create_code(DevicePermission::Full, None);
    fx.service
        .pair(&created.code, key, "laptop")
        .await
        .expect("window passed");
}

#[tokio::test]
async fn bad_name_does_not_burn_the_code() {
    let fx = fx();
    let (_, key) = client(1);
    let created = fx.service.create_code(DevicePermission::Full, None);
    let result = fx.service.pair(&created.code, key, " ").await;
    assert!(matches!(result, Err(PairError::Invalid(_))));
    pair_ok(&fx, &created.code, key).await;
}

async fn pair_ok(fx: &crate::support::Fx, code: &str, key: kas_domain::ClientKey) {
    fx.service.pair(code, key, "laptop").await.expect("pair");
}

#[tokio::test]
async fn helper_pairs() {
    let fx = fx();
    let (_, key) = client(3);
    pair(&fx, key, DevicePermission::Full).await.expect("pair");
}

/// Submits `count` wrong codes; each must be rejected as unauthorized.
async fn wrong_codes(fx: &Fx, key: ClientKey, count: u32) {
    for _ in 0..count {
        let result = fx.service.pair("ZZZZZ-ZZZZZ", key, "laptop").await;
        assert!(matches!(result, Err(PairError::Unauthorized)));
    }
}

/// A fixture, a device key and a fresh full-permission code.
fn with_code() -> (Fx, ClientKey, String) {
    let fx = fx();
    let (_, key) = client(1);
    let code = fx.service.create_code(DevicePermission::Full, None).code;
    (fx, key, code)
}

async fn assert_pair_rejected(fx: &Fx, key: ClientKey, code: &str) {
    let result = fx.service.pair(code, key, "laptop").await;
    assert!(matches!(result, Err(PairError::Unauthorized)));
}

#[tokio::test]
async fn pairing_is_open_only_while_an_unused_unexpired_code_exists() {
    let fx = fx();
    assert!(!fx.service.pairing_open());
    let (_, key) = client(1);
    let created = fx.service.create_code(DevicePermission::Full, None);
    assert!(fx.service.pairing_open());
    fx.service
        .pair(&created.code, key, "laptop")
        .await
        .expect("pair");
    assert!(!fx.service.pairing_open(), "a used code closes the window");
    fx.service.create_code(DevicePermission::Full, None);
    assert!(fx.service.pairing_open());
    fx.clock.advance(Duration::from_secs(10 * 60 + 1));
    assert!(
        !fx.service.pairing_open(),
        "an expired code closes the window"
    );
}
