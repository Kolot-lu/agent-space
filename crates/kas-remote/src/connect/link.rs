//! One task per device: open the transport, handshake, ping, report status, back off.

use super::backoff::Backoff;
use super::error::LinkError;
use super::forward::ForwardTransport;
use super::session::{open_device, ping};
use super::status::{StatusBoard, now_millis};
use super::store::DeviceStore;
use super::transport::TransportOpener;
use crate::DeviceKeys;
use kas_domain::ClientKey;
use kas_protocol::{ConnectPath, DeviceRecord, DeviceStatus};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;

const PING_TIMEOUT: Duration = Duration::from_secs(10);

/// What every link needs from the sidecar.
pub(crate) struct LinkContext {
    pub(crate) keys: Arc<DeviceKeys>,
    pub(crate) opener: Arc<dyn TransportOpener>,
    pub(crate) board: Arc<StatusBoard>,
    pub(crate) store: Arc<Mutex<DeviceStore>>,
    pub(crate) ping_interval: Duration,
}

/// Where the proxy can dial, and how to forward ports, while the transport is up.
#[derive(Clone)]
pub(crate) struct Endpoint {
    pub(crate) url: String,
    pub(crate) forwarder: Option<Arc<dyn ForwardTransport>>,
}

/// Handle to a device's link task. Dropping it stops the task and closes the transport.
pub(crate) struct Link {
    task: JoinHandle<()>,
    wake: Arc<Notify>,
    endpoint: watch::Receiver<Option<Endpoint>>,
}

impl Link {
    pub(crate) fn spawn(record: DeviceRecord, ctx: Arc<LinkContext>) -> Self {
        let wake = Arc::new(Notify::new());
        let (tx, endpoint) = watch::channel(None);
        let task = tokio::spawn(run(record, ctx, Arc::clone(&wake), tx));
        Self {
            task,
            wake,
            endpoint,
        }
    }

    /// Stops the task and waits until the transport is closed.
    pub(crate) async fn stop(mut self) {
        self.task.abort();
        let _ = (&mut self.task).await;
    }

    /// Drops the current connection and tries again now.
    pub(crate) fn reconnect(&self) {
        self.wake.notify_one();
    }

    pub(crate) fn watcher(&self) -> EndpointWatch {
        EndpointWatch(self.endpoint.clone())
    }
}

/// Waits for a link's transport to come up.
pub(crate) struct EndpointWatch(watch::Receiver<Option<Endpoint>>);

impl EndpointWatch {
    /// The dial address, waiting up to `wait` for it.
    pub(crate) async fn get(mut self, wait: Duration) -> Option<Endpoint> {
        let ready = tokio::time::timeout(wait, self.0.wait_for(Option::is_some)).await;
        ready.ok()?.ok()?.clone()
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn run(
    record: DeviceRecord,
    ctx: Arc<LinkContext>,
    wake: Arc<Notify>,
    endpoint: watch::Sender<Option<Endpoint>>,
) {
    let id = record.id.clone();
    let Ok(pinned) = ClientKey::from_b64(&record.daemon_key) else {
        ctx.board.set(&id, DeviceStatus::Unauthorized);
        return;
    };
    let mut backoff = Backoff::new();
    loop {
        ctx.board.set(&id, DeviceStatus::Connecting);
        let failure = tokio::select! {
            failure = attempt(&record, pinned, &ctx, &endpoint, &mut backoff) => Some(failure),
            () = wake.notified() => None,
        };
        let _ = endpoint.send(None);
        let Some(failure) = failure else {
            backoff.reset();
            continue;
        };
        report(&ctx.board, &id, &failure);
        if failure.is_terminal() {
            // Retrying cannot help until the user changes something or asks to reconnect.
            wake.notified().await;
            backoff.reset();
            continue;
        }
        tokio::select! {
            () = tokio::time::sleep(backoff.next_delay()) => {}
            () = wake.notified() => backoff.reset(),
        }
    }
}

/// Keeps the original `since` while the device stays offline.
fn report(board: &StatusBoard, id: &str, failure: &LinkError) {
    let mut status = failure.status(now_millis());
    if let (Some(DeviceStatus::Offline { since, .. }), DeviceStatus::Offline { since: new, .. }) =
        (board.get(id), &mut status)
    {
        *new = since;
    }
    board.set(id, status);
}

/// Runs until the link breaks; the returned error says why.
async fn attempt(
    record: &DeviceRecord,
    pinned: ClientKey,
    ctx: &LinkContext,
    endpoint: &watch::Sender<Option<Endpoint>>,
    backoff: &mut Backoff,
) -> LinkError {
    let mut opened = match ctx.opener.open(&record.transport).await {
        Ok(opened) => opened,
        Err(err) => return LinkError::Transport(err.0),
    };
    let _ = endpoint.send(Some(Endpoint {
        url: opened.url().to_owned(),
        forwarder: opened.forwarder(),
    }));
    let mut conn = match open_device(opened.url(), &ctx.keys, pinned).await {
        Ok(conn) => conn,
        Err(err) => return opened.explain(err),
    };
    touch(ctx, &record.id);
    let mut sequence = 0u64;
    loop {
        sequence += 1;
        match ping(&mut conn.ws, sequence, PING_TIMEOUT).await {
            Ok(rtt_ms) => {
                backoff.reset();
                let path: ConnectPath = opened.path();
                ctx.board
                    .set(&record.id, DeviceStatus::Online { path, rtt_ms });
            }
            Err(err) => return err,
        }
        // A path change is reported at once instead of at the next scheduled ping.
        tokio::select! {
            () = tokio::time::sleep(ctx.ping_interval) => {}
            () = opened.path_changed() => {}
        }
    }
}

fn touch(ctx: &LinkContext, id: &str) {
    let mut store = ctx
        .store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Err(err) = store.touch(id, now_millis()) {
        tracing::warn!(error = %err, "could not record last_seen");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::transport::{OpenedTransport, TransportError};
    use kas_protocol::{DevicePermission, Transport, UnixMillis};
    use tokio::time::Instant;

    struct Failing(Arc<Mutex<Vec<Instant>>>);

    #[async_trait::async_trait]
    impl TransportOpener for Failing {
        async fn open(&self, _: &Transport) -> Result<OpenedTransport, TransportError> {
            self.0.lock().expect("log").push(Instant::now());
            Err(TransportError("down".into()))
        }
    }

    #[tokio::test(start_paused = true)]
    async fn failed_attempts_back_off_from_one_to_sixty_seconds() {
        let dir = tempfile::tempdir().expect("dir");
        let attempts = Arc::new(Mutex::new(Vec::new()));
        let ctx = Arc::new(LinkContext {
            keys: Arc::new(DeviceKeys::from_seed(&[1; 32])),
            opener: Arc::new(Failing(Arc::clone(&attempts))),
            board: Arc::new(StatusBoard::new()),
            store: Arc::new(Mutex::new(DeviceStore::load(dir.path()).expect("store"))),
            ping_interval: Duration::from_secs(15),
        });
        let record = DeviceRecord {
            id: "d".into(),
            name: "vps".into(),
            daemon_key: DeviceKeys::from_seed(&[2; 32]).public_key().to_b64(),
            transport: Transport::Direct {
                url: "ws://10.0.0.2:7420".into(),
            },
            permission: DevicePermission::Full,
            added_at: UnixMillis(1),
            last_seen: None,
        };
        let link = Link::spawn(record, Arc::clone(&ctx));
        tokio::time::sleep(Duration::from_secs(184)).await;
        let times = attempts.lock().expect("log").clone();
        let gaps: Vec<u64> = times.windows(2).map(|w| (w[1] - w[0]).as_secs()).collect();
        assert_eq!(gaps, [1, 2, 4, 8, 16, 32, 60, 60]);
        assert!(matches!(
            ctx.board.get("d"),
            Some(DeviceStatus::Offline { .. })
        ));
        link.stop().await;
    }
}
