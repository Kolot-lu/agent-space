//! The device registry: stored records, their links and the `/control` request handlers.

use super::direct::ui_url;
use super::error::{ConnectError, LinkError};
use super::link::{Link, LinkContext};
use super::session;
use super::status::{StatusBoard, now_millis};
use super::store::DeviceStore;
use super::transport::TransportError;
use crate::{DeviceId, DeviceKeys};
use kas_domain::ClientKey;
use kas_protocol::{
    ApiError, Command, ControlOutcome, ControlOutput, ControlRequest, DeviceRecord, ErrorCode,
    SensitiveString, Transport,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const NAME_LIMIT: usize = 64;

type Reply = Result<ControlOutput, ApiError>;

/// All devices of this laptop and the tasks that keep them connected.
pub(crate) struct Registry {
    ctx: Arc<LinkContext>,
    links: Mutex<HashMap<String, Link>>,
    client_name: String,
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

fn check_transport(transport: &Transport) -> Result<(), ApiError> {
    if let Transport::Direct { url } = transport {
        ui_url(url).map_err(|err| failure(ErrorCode::BadRequest, err.0))?;
    }
    Ok(())
}

impl Registry {
    /// Starts a link for every stored device.
    pub(crate) fn start(ctx: Arc<LinkContext>, client_name: String) -> Self {
        let records = lock(&ctx.store).all();
        let links = records
            .into_iter()
            .map(|record| (record.id.clone(), Link::spawn(record, Arc::clone(&ctx))))
            .collect();
        Self {
            ctx,
            links: Mutex::new(links),
            client_name,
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
        let watch = {
            let links = self.links();
            links.get(device)?.watcher()
        };
        watch.get(wait).await.map(|endpoint| endpoint.url)
    }

    /// Stops every link and closes every transport.
    pub(crate) async fn shutdown(&self) {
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
        let name = clean_name(name)?;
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
        .map_err(|err| pairing_error(&err))?;
        drop(opened);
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
        self.stop_link(device).await;
        self.ctx.board.forget(device);
        lock(&self.ctx.store)
            .remove(device)
            .map_err(|err| internal(&err))?;
        Ok(ControlOutput::Removed {
            revoked_remote: revoked,
        })
    }

    /// Asks the daemon to revoke this laptop's key, then proves it by failing a fresh handshake.
    async fn revoke_remote(&self, record: &DeviceRecord) -> bool {
        let Ok(pinned) = ClientKey::from_b64(&record.daemon_key) else {
            return false;
        };
        let live = self.dial_url(&record.id, std::time::Duration::ZERO).await;
        let (url, _guard) = match live {
            Some(url) => (url, None),
            None => match self.ctx.opener.open(&record.transport).await {
                Ok(opened) => (opened.url().to_owned(), Some(opened)),
                Err(_) => return false,
            },
        };
        match session::open_device(&url, &self.ctx.keys, pinned).await {
            Err(LinkError::Unauthorized) => return true,
            Err(_) => return false,
            Ok(mut conn) => {
                let command = Command::RevokeClient {
                    key: self.ctx.keys.public_key().to_b64(),
                };
                // The daemon may drop this session before the answer arrives; the fresh
                // handshake below is the proof either way.
                let _ = session::request(&mut conn.ws, command).await;
            }
        }
        matches!(
            session::open_device(&url, &self.ctx.keys, pinned).await,
            Err(LinkError::Unauthorized)
        )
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
