//! The device registry: stored records, their links and the `/control` request handlers.

use super::error::{ConnectError, LinkError};
use super::forward::Forwards;
use super::link::{Endpoint, Link, LinkContext};
use super::session;
use super::status::{StatusBoard, now_millis};
use super::store::DeviceStore;
use super::transport::{TransportError, check_transport as check};
use crate::{DeviceId, DeviceKeys};
use kas_protocol::{
    ApiError, ControlOutcome, ControlOutput, ControlRequest, DeviceRecord, ErrorCode,
    SensitiveString, Transport, UNNAMED_DAEMON_NAME,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const NAME_LIMIT: usize = 64;
/// Label of a device whose daemon reports no usable name.
const FALLBACK_NAME: &str = "Remote device";

mod dial;
mod forwarding;
mod revoke;

type Reply = Result<ControlOutput, ApiError>;

/// All devices of this laptop and the tasks that keep them connected.
pub(crate) struct Registry {
    ctx: Arc<LinkContext>,
    links: Mutex<HashMap<String, Link>>,
    client_name: String,
    forwards: Arc<Forwards>,
    watcher: tokio::task::JoinHandle<()>,
}

fn failure(code: ErrorCode, message: impl Into<String>) -> ApiError {
    ApiError {
        code,
        message: message.into(),
    }
}

fn not_found() -> ApiError {
    failure(ErrorCode::NotFound, "no such device")
}

fn internal(err: &ConnectError) -> ApiError {
    tracing::error!(error = %err, "device registry failure");
    failure(ErrorCode::Internal, "could not save the device list")
}

fn clean_name(name: &str) -> Result<String, ApiError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > NAME_LIMIT || name.chars().any(char::is_control) {
        return Err(failure(
            ErrorCode::BadRequest,
            "the device name must be 1 to 64 characters",
        ));
    }
    Ok(name.to_owned())
}

/// The label for a device the user gave no name: what its daemon calls itself.
fn reported_name(daemon_name: &str) -> String {
    let name: String = daemon_name
        .chars()
        .filter(|c| !c.is_control())
        .take(NAME_LIMIT)
        .collect();
    let name = name.trim();
    if name.is_empty() || name == UNNAMED_DAEMON_NAME {
        FALLBACK_NAME.to_owned()
    } else {
        name.to_owned()
    }
}

fn check_transport(transport: &Transport) -> Result<(), ApiError> {
    check(transport).map_err(|err| failure(ErrorCode::BadRequest, err.0))
}

impl Registry {
    /// Starts a link for every stored device. `avoid` lists the local ports forwards never use.
    pub(crate) fn start(ctx: Arc<LinkContext>, client_name: String, avoid: Vec<u16>) -> Self {
        let records = lock(&ctx.store).all();
        let links = records
            .into_iter()
            .map(|record| (record.id.clone(), Link::spawn(record, Arc::clone(&ctx))))
            .collect();
        let forwards = Arc::new(Forwards::new(Arc::clone(&ctx.board), avoid));
        let watcher = tokio::spawn(forwarding::close_when_offline(
            ctx.board.subscribe(),
            Arc::clone(&forwards),
        ));
        Self {
            ctx,
            links: Mutex::new(links),
            client_name,
            forwards,
            watcher,
        }
    }

    fn links(&self) -> std::sync::MutexGuard<'_, HashMap<String, Link>> {
        self.links
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(crate) fn board(&self) -> &StatusBoard {
        &self.ctx.board
    }

    pub(crate) fn record(&self, device: &str) -> Option<DeviceRecord> {
        lock(&self.ctx.store).get(device)
    }

    pub(crate) fn keys(&self) -> &DeviceKeys {
        &self.ctx.keys
    }

    /// Where to dial `device`, waiting up to `wait` for its transport to come up.
    pub(crate) async fn dial_url(&self, device: &str, wait: std::time::Duration) -> Option<String> {
        self.endpoint(device, wait)
            .await
            .map(|endpoint| endpoint.url)
    }

    async fn endpoint(&self, device: &str, wait: std::time::Duration) -> Option<Endpoint> {
        let watch = {
            let links = self.links();
            links.get(device)?.watcher()
        };
        watch.get(wait).await
    }

    /// Stops every link and closes every transport.
    pub(crate) async fn shutdown(&self) {
        self.watcher.abort();
        self.forwards.close_all();
        let links: Vec<Link> = {
            let mut map = self.links();
            map.drain().map(|(_, link)| link).collect()
        };
        for link in links {
            link.stop().await;
        }
    }

    pub(crate) async fn handle(&self, request: ControlRequest) -> ControlOutcome {
        let result = match request {
            ControlRequest::ListDevices => Ok(ControlOutput::Devices {
                devices: lock(&self.ctx.store).all(),
            }),
            ControlRequest::DeviceStatusNow => Ok(self.statuses()),
            ControlRequest::AddDevice {
                name,
                transport,
                pair_code,
            } => self.add(&name, transport, &pair_code).await,
            ControlRequest::RenameDevice { device, name } => self.rename(&device, &name),
            ControlRequest::SetTransport { device, transport } => {
                self.set_transport(&device, transport).await
            }
            ControlRequest::RemoveDevice {
                device,
                revoke_remote,
            } => self.remove(&device, revoke_remote).await,
            ControlRequest::ReconnectDevice { device } => self.reconnect(&device),
            ControlRequest::OpenForward {
                device,
                port,
                local_port,
            } => self.open_forward(&device, port, local_port).await,
            ControlRequest::CloseForward { device, local_port } => self
                .forwards
                .close(&device, local_port)
                .map(|forward| ControlOutput::Forward { forward }),
            ControlRequest::ListForwards { device } => Ok(ControlOutput::Forwards {
                forwards: self.forwards.list(device.as_deref()),
            }),
        };
        match result {
            Ok(output) => ControlOutcome::Success { output },
            Err(error) => ControlOutcome::Failure { error },
        }
    }

    fn statuses(&self) -> ControlOutput {
        let ids: Vec<String> = lock(&self.ctx.store)
            .all()
            .into_iter()
            .map(|record| record.id)
            .collect();
        ControlOutput::Statuses {
            statuses: self.ctx.board.entries(&ids),
        }
    }

    async fn add(&self, name: &str, transport: Transport, code: &SensitiveString) -> Reply {
        let typed = if name.trim().is_empty() {
            None
        } else {
            Some(clean_name(name)?)
        };
        check_transport(&transport)?;
        let opened = self
            .ctx
            .opener
            .open(&transport)
            .await
            .map_err(|TransportError(message)| failure(ErrorCode::ProviderUnavailable, message))?;
        let paired = session::pair(
            opened.url(),
            &self.ctx.keys,
            code.as_str(),
            &self.client_name,
        )
        .await
        .map_err(|err| pairing_error(&opened.explain(err)))?;
        drop(opened);
        let name = typed.unwrap_or_else(|| reported_name(&paired.daemon_name));
        let record = DeviceRecord {
            id: DeviceId::from_key(&paired.daemon_key).to_string(),
            name,
            daemon_key: paired.daemon_key.to_b64(),
            transport,
            permission: paired.permission,
            added_at: now_millis(),
            last_seen: None,
        };
        {
            let mut store = lock(&self.ctx.store);
            if let Some(existing) = store.get(&record.id) {
                let message = format!("this daemon is already added as {}", existing.name);
                return Err(failure(ErrorCode::AlreadyExists, message));
            }
            store.insert(record.clone()).map_err(|err| internal(&err))?;
        }
        self.start_link(record.clone());
        Ok(ControlOutput::Device { device: record })
    }

    fn rename(&self, device: &str, name: &str) -> Reply {
        let name = clean_name(name)?;
        let updated = lock(&self.ctx.store)
            .update(device, |record| record.name = name)
            .map_err(|err| internal(&err))?;
        updated.map_or_else(
            || Err(not_found()),
            |device| Ok(ControlOutput::Device { device }),
        )
    }

    async fn set_transport(&self, device: &str, transport: Transport) -> Reply {
        check_transport(&transport)?;
        let updated = lock(&self.ctx.store)
            .update(device, |record| record.transport = transport)
            .map_err(|err| internal(&err))?;
        let record = updated.ok_or_else(not_found)?;
        self.forwards.close_device(device);
        self.stop_link(device).await;
        self.start_link(record.clone());
        Ok(ControlOutput::Device { device: record })
    }

    fn reconnect(&self, device: &str) -> Reply {
        let links = self.links();
        links.get(device).ok_or_else(not_found)?.reconnect();
        Ok(ControlOutput::Done)
    }

    async fn remove(&self, device: &str, revoke_remote: bool) -> Reply {
        let record = self.record(device).ok_or_else(not_found)?;
        let revoked = revoke_remote && self.revoke_remote(&record).await;
        self.forwards.close_device(device);
        self.stop_link(device).await;
        self.ctx.board.forget(device);
        lock(&self.ctx.store)
            .remove(device)
            .map_err(|err| internal(&err))?;
        Ok(ControlOutput::Removed {
            revoked_remote: revoked,
        })
    }

    fn start_link(&self, record: DeviceRecord) {
        let id = record.id.clone();
        let link = Link::spawn(record, Arc::clone(&self.ctx));
        let mut links = self.links();
        links.insert(id, link);
    }

    async fn stop_link(&self, device: &str) {
        let link = {
            let mut links = self.links();
            links.remove(device)
        };
        if let Some(link) = link {
            link.stop().await;
        }
    }
}

fn pairing_error(err: &LinkError) -> ApiError {
    match err {
        LinkError::Unauthorized => failure(
            ErrorCode::Unauthorized,
            "the pairing code was not accepted (wrong, expired or already used)",
        ),
        other => other.api(),
    }
}

fn lock(store: &Mutex<DeviceStore>) -> std::sync::MutexGuard<'_, DeviceStore> {
    store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::{FALLBACK_NAME, reported_name};

    #[test]
    fn a_reported_name_is_trimmed_and_cut() {
        assert_eq!(reported_name("  build-box\n"), "build-box");
        assert_eq!(reported_name(&"a".repeat(200)), "a".repeat(64));
    }

    #[test]
    fn a_daemon_without_a_name_gets_the_fallback() {
        assert_eq!(reported_name(""), FALLBACK_NAME);
        assert_eq!(reported_name("kas daemon"), FALLBACK_NAME);
    }
}
