//! Shared fixtures.

use kas_app::testing::{
    FakeDeviceCrypto, FakePairedClientRepo, FakeRemoteAuditRepo, FixedClock, RecordingEventBus,
};
use kas_app::{DeviceCrypto, PairError, RemoteAccessService};
use kas_domain::{ClientKey, DevicePermission};
use std::sync::Arc;
use time::OffsetDateTime;

pub(crate) struct Fx {
    pub(crate) service: RemoteAccessService,
    pub(crate) clock: Arc<FixedClock>,
    pub(crate) bus: Arc<RecordingEventBus>,
    pub(crate) daemon: Arc<FakeDeviceCrypto>,
}

pub(crate) fn fx() -> Fx {
    let clock = Arc::new(FixedClock::new(
        OffsetDateTime::UNIX_EPOCH + time::Duration::days(20_000),
    ));
    let bus = Arc::new(RecordingEventBus::new());
    let daemon = Arc::new(FakeDeviceCrypto::new(9));
    let service = RemoteAccessService::new(
        Arc::new(FakePairedClientRepo::new()),
        Arc::new(FakeRemoteAuditRepo::new()),
        daemon.clone(),
        clock.clone(),
        bus.clone(),
        "vps".into(),
    );
    Fx {
        service,
        clock,
        bus,
        daemon,
    }
}

pub(crate) fn client(seed: u8) -> (FakeDeviceCrypto, ClientKey) {
    let crypto = FakeDeviceCrypto::new(seed);
    let key = crypto.public_key();
    (crypto, key)
}

/// Pairs a client through a fresh code.
pub(crate) async fn pair(
    fx: &Fx,
    key: ClientKey,
    permission: DevicePermission,
) -> Result<(), PairError> {
    let created = fx.service.create_code(permission, None);
    fx.service
        .pair(&created.code, key, "laptop")
        .await
        .map(|_| ())
}
