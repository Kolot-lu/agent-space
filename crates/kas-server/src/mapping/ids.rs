//! Wire id strings → domain typed ids.

use kas_domain::{self as domain};
use kas_protocol::{self as wire, ApiError, ErrorCode};

/// Parses a wire project id into a domain id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_project_id(id: &wire::ProjectId) -> Result<domain::ProjectId, ApiError> {
    parse_uuid_id(id.as_str(), "project")
}

/// Parses a wire agent id into a domain id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_agent_id(id: &wire::AgentId) -> Result<domain::AgentId, ApiError> {
    parse_uuid_id(id.as_str(), "agent")
}

/// Parses a wire permission-request id into a domain id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_permission_request_id(
    id: &wire::PermissionRequestId,
) -> Result<domain::PermissionRequestId, ApiError> {
    parse_uuid_id(id.as_str(), "permission request")
}

/// Parses a wire repo id into a domain id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_repo_id(id: &wire::RepoId) -> Result<domain::RepoId, ApiError> {
    parse_uuid_id(id.as_str(), "repo")
}

/// Parses a wire command-run id into a domain id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_command_id(id: &wire::CommandId) -> Result<domain::CommandId, ApiError> {
    parse_uuid_id(id.as_str(), "command")
}

fn parse_uuid_id<T: std::str::FromStr>(raw: &str, label: &str) -> Result<T, ApiError> {
    raw.parse().map_err(|_| ApiError {
        code: ErrorCode::BadRequest,
        message: format!("invalid {label} id `{raw}`"),
    })
}
