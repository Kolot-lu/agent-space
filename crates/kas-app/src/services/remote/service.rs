//! [`RemoteAccessService`]: pairing, device authentication, permissions and audit.

use super::codes::Codes;
use super::types::{
    Challenge, CreatedCode, DeviceSession, PairAccepted, PairError, RemoteAudit, Unauthorized,
};
use crate::ports::{Clock, DeviceCrypto, PairedClientRepo, RemoteAuditRepo};
use crate::services::lock;
use crate::{AppError, AppEvent, AppResult, EventBus};
use kas_domain::{
    AuditOutcome, ClientKey, DevicePermission, PairedClient, RemoteAuditEntry, client_message,
    server_message,
};
use std::sync::{Arc, Mutex};
use time::Duration;

const AUDIT_RETENTION_DAYS: i64 = 90;

/// Remote device access use cases.
pub struct RemoteAccessService {
    clients: Arc<dyn PairedClientRepo>,
    audit: Arc<dyn RemoteAuditRepo>,
    crypto: Arc<dyn DeviceCrypto>,
    clock: Arc<dyn Clock>,
    bus: Arc<dyn EventBus>,
    daemon_name: String,
    codes: Mutex<Codes>,
}

impl RemoteAccessService {
    /// Builds the service over its ports.
    #[must_use]
    pub fn new(
        clients: Arc<dyn PairedClientRepo>,
        audit: Arc<dyn RemoteAuditRepo>,
        crypto: Arc<dyn DeviceCrypto>,
        clock: Arc<dyn Clock>,
        bus: Arc<dyn EventBus>,
        daemon_name: String,
    ) -> Self {
        Self {
            clients,
            audit,
            crypto,
            clock,
            bus,
            daemon_name,
            codes: Mutex::new(Codes::default()),
        }
    }

    /// This daemon's public key.
    #[must_use]
    pub fn daemon_key(&self) -> ClientKey {
        self.crypto.public_key()
    }

    /// Creates a one-time pairing code.
    pub fn create_code(&self, permission: DevicePermission, name: Option<String>) -> CreatedCode {
        let code = self.crypto.random_code();
        let display = code.display();
        let expires_at = lock(&self.codes).create(code, permission, name, self.clock.now());
        let daemon_key = self.crypto.public_key();
        CreatedCode {
            code: display,
            expires_at,
            permission,
            fingerprint: self.crypto.fingerprint(&daemon_key),
            daemon_key,
            daemon_name: self.daemon_name.clone(),
        }
    }

    /// Whether a pairing code is open right now (unexpired and not yet used).
    #[must_use]
    pub fn pairing_open(&self) -> bool {
        lock(&self.codes).any_open(self.clock.now())
    }

    /// Redeems a pairing code for a new paired client.
    ///
    /// # Errors
    /// [`PairError::RateLimited`] when the hourly failure limit is reached (the code is not
    /// checked), [`PairError::Unauthorized`] for a wrong, expired or used code,
    /// [`PairError::Invalid`] for a bad name, or storage failures.
    pub async fn pair(
        &self,
        code: &str,
        client_key: ClientKey,
        client_name: &str,
    ) -> Result<PairAccepted, PairError> {
        let now = self.clock.now();
        PairedClient::new(client_key, client_name, DevicePermission::Full, now)?;
        let redeemed = {
            let mut codes = lock(&self.codes);
            if codes.limited(now) {
                return Err(PairError::RateLimited);
            }
            codes.redeem(code, now).ok_or(PairError::Unauthorized)?
        };
        let name = redeemed.name.as_deref().unwrap_or(client_name);
        let client = PairedClient::new(client_key, name, redeemed.permission, now)?;
        self.clients.save(&client).await?;
        self.bus.publish(AppEvent::RemoteClientsChanged);
        Ok(PairAccepted {
            daemon_key: self.crypto.public_key(),
            daemon_name: self.daemon_name.clone(),
            permission: redeemed.permission,
        })
    }

    /// Answers `DeviceHello`: a fresh nonce and the daemon's signature over the client's nonce.
    #[must_use]
    pub fn challenge(&self, client_key: &ClientKey, nonce_c: &[u8; 32]) -> Challenge {
        Challenge {
            daemon_key: self.crypto.public_key(),
            nonce_s: self.crypto.random_bytes32(),
            sig_s: self.crypto.sign(&server_message(nonce_c, client_key)),
        }
    }

    /// Verifies the client's proof and the client's standing.
    ///
    /// The signature check and the lookup both always run, so an unknown key, a revoked key and
    /// a bad signature take the same path and return the same error.
    ///
    /// # Errors
    /// [`Unauthorized`] for any failure.
    pub async fn verify_proof(
        &self,
        client_key: &ClientKey,
        nonce_s: &[u8; 32],
        sig_c: &[u8; 64],
    ) -> Result<DeviceSession, Unauthorized> {
        let message = client_message(nonce_s, &self.crypto.public_key());
        let signed = self.crypto.verify(client_key, &message, sig_c);
        let standing = self.active(client_key).await;
        match (signed, standing) {
            (true, Ok(client)) => {
                let session = DeviceSession {
                    name: client.name().to_owned(),
                    permission: client.permission(),
                };
                let _ = self.clients.save(&client.seen(self.clock.now())).await;
                Ok(session)
            }
            _ => Err(Unauthorized),
        }
    }

    /// Current permission of an active client.
    ///
    /// # Errors
    /// [`Unauthorized`] for unknown, revoked or unreadable clients (identical for all).
    pub async fn authorize(&self, key: &ClientKey) -> Result<DevicePermission, Unauthorized> {
        self.active(key).await.map(|client| client.permission())
    }

    /// Name and current permission of an active client.
    ///
    /// # Errors
    /// [`Unauthorized`] for unknown, revoked or unreadable clients (identical for all).
    pub async fn session_of(&self, key: &ClientKey) -> Result<DeviceSession, Unauthorized> {
        self.active(key).await.map(|client| DeviceSession {
            name: client.name().to_owned(),
            permission: client.permission(),
        })
    }

    async fn active(&self, key: &ClientKey) -> Result<PairedClient, Unauthorized> {
        match self.clients.get(key).await {
            Ok(Some(client)) if !client.is_revoked() => Ok(client),
            _ => Err(Unauthorized),
        }
    }

    /// Lists paired clients, oldest first.
    ///
    /// # Errors
    /// Storage failures.
    pub async fn list_clients(&self) -> AppResult<Vec<PairedClient>> {
        self.clients.list().await
    }

    /// Revokes a client and closes its live sessions.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an unknown key, or storage failures.
    pub async fn revoke(&self, key: &ClientKey) -> AppResult<()> {
        let client = self.require(key).await?;
        if !client.is_revoked() {
            self.clients.save(&client.revoked(self.clock.now())).await?;
        }
        self.bus.publish(AppEvent::RemoteClientRevoked(*key));
        self.bus.publish(AppEvent::RemoteClientsChanged);
        Ok(())
    }

    /// Changes the permission of a client.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an unknown key, or storage failures.
    pub async fn set_permission(
        &self,
        key: &ClientKey,
        permission: DevicePermission,
    ) -> AppResult<()> {
        let client = self.require(key).await?;
        self.clients
            .save(&client.with_permission(permission))
            .await?;
        self.bus.publish(AppEvent::RemoteClientsChanged);
        Ok(())
    }

    async fn require(&self, key: &ClientKey) -> AppResult<PairedClient> {
        self.clients
            .get(key)
            .await?
            .ok_or_else(|| AppError::NotFound {
                entity: "paired_client",
                id: self.crypto.fingerprint(key),
            })
    }

    /// Writes one audit row (variant name only).
    ///
    /// # Errors
    /// Storage failures.
    pub async fn record(&self, event: RemoteAudit<'_>) -> AppResult<()> {
        self.audit
            .append(&RemoteAuditEntry {
                client_key: event.key,
                client_name: event.name.to_owned(),
                command: event.command.to_owned(),
                at: self.clock.now(),
                outcome: if event.ok {
                    AuditOutcome::Ok
                } else {
                    AuditOutcome::Error
                },
            })
            .await
    }

    /// Lists audit rows, newest first.
    ///
    /// # Errors
    /// Storage failures.
    pub async fn list_audit(
        &self,
        limit: u32,
        client: Option<&ClientKey>,
    ) -> AppResult<Vec<RemoteAuditEntry>> {
        self.audit.list(limit, client).await
    }

    /// Deletes audit rows older than 90 days; returns how many.
    ///
    /// # Errors
    /// Storage failures.
    pub async fn prune_audit(&self) -> AppResult<u32> {
        let cutoff = self.clock.now() - Duration::days(AUDIT_RETENTION_DAYS);
        self.audit.prune_before(cutoff).await
    }
}
