//! Remote device DTO mapping.

use super::time::unix_millis;
use kas_app::{AppError, CreatedCode};
use kas_domain::{
    AuditOutcome, ClientKey, DevicePermission as DomainPermission, PairedClient, RemoteAuditEntry,
};
use kas_protocol::{
    ApiError, AuditOutcomeDto, DevicePermission, ErrorCode, PairedClientDto, PairingCodeDto,
    RemoteAuditDto,
};

/// Domain permission → wire permission.
#[must_use]
pub(crate) fn permission_to_wire(permission: DomainPermission) -> DevicePermission {
    match permission {
        DomainPermission::Full => DevicePermission::Full,
        DomainPermission::ViewOnly => DevicePermission::ViewOnly,
    }
}

/// Wire permission → domain permission.
#[must_use]
pub(crate) fn permission_from_wire(permission: DevicePermission) -> DomainPermission {
    match permission {
        DevicePermission::Full => DomainPermission::Full,
        DevicePermission::ViewOnly => DomainPermission::ViewOnly,
    }
}

/// Parses a standard-base64 public key from a request.
///
/// # Errors
/// [`ErrorCode::BadRequest`] when the text is not a 32-byte key.
pub(crate) fn parse_client_key(text: &str) -> Result<ClientKey, ApiError> {
    ClientKey::from_b64(text).map_err(|err| super::api_error(AppError::Domain(err)))
}

/// Paired client → wire DTO.
#[must_use]
pub(crate) fn paired_client(client: &PairedClient) -> PairedClientDto {
    PairedClientDto {
        key: client.key().to_b64(),
        name: client.name().to_owned(),
        permission: permission_to_wire(client.permission()),
        created_at: unix_millis(client.created_at()),
        last_seen: client.last_seen().map(unix_millis),
        revoked_at: client.revoked_at().map(unix_millis),
    }
}

/// Audit entry → wire DTO.
#[must_use]
pub(crate) fn audit_entry(entry: &RemoteAuditEntry) -> RemoteAuditDto {
    RemoteAuditDto {
        client_key: entry.client_key.to_b64(),
        client_name: entry.client_name.clone(),
        command: entry.command.clone(),
        at: unix_millis(entry.at),
        outcome: match entry.outcome {
            AuditOutcome::Ok => AuditOutcomeDto::Ok,
            AuditOutcome::Error => AuditOutcomeDto::Error,
        },
    }
}

/// New pairing code → wire DTO including the `kas://pair` link.
#[must_use]
pub(crate) fn pairing_code(created: &CreatedCode) -> PairingCodeDto {
    PairingCodeDto {
        link: format!(
            "kas://pair?code={}&fp={}",
            created.code, created.fingerprint
        ),
        code: created.code.clone(),
        expires_at: unix_millis(created.expires_at),
        permission: permission_to_wire(created.permission),
        daemon_key: created.daemon_key.to_b64(),
        daemon_name: created.daemon_name.clone(),
        fingerprint: created.fingerprint.clone(),
    }
}

/// Error sent for any handshake or authorization failure; never says which check failed.
#[must_use]
pub(crate) fn unauthorized() -> ApiError {
    ApiError {
        code: ErrorCode::Unauthorized,
        message: "device not authorized".into(),
    }
}
