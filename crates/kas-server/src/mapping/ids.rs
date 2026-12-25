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

/// Parses a wire merge-entry id into a domain id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_merge_entry_id(
    id: &wire::MergeEntryId,
) -> Result<domain::MergeEntryId, ApiError> {
    parse_uuid_id(id.as_str(), "merge entry")
}

/// Parses a wire task id into a domain id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_task_id(id: &wire::TaskId) -> Result<domain::TaskId, ApiError> {
    parse_uuid_id(id.as_str(), "task")
}

/// Parses a wire memory-record id into a domain id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_memory_record_id(
    id: &wire::MemoryRecordId,
) -> Result<domain::MemoryRecordId, ApiError> {
    parse_uuid_id(id.as_str(), "memory record")
}

/// Parses a wire feed-entry id into a domain id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_feed_entry_id(id: &wire::FeedEntryId) -> Result<domain::FeedEntryId, ApiError> {
    parse_uuid_id(id.as_str(), "feed entry")
}

/// Parses a wire secret id into a domain id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_secret_id(id: &wire::SecretId) -> Result<domain::SecretId, ApiError> {
    parse_uuid_id(id.as_str(), "secret")
}

/// Parses a wire attachment id into a domain id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_attachment_id(
    id: &wire::AttachmentId,
) -> Result<domain::AttachmentId, ApiError> {
    parse_uuid_id(id.as_str(), "attachment")
}

/// Parses a wire queued-prompt id into a domain id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_queued_prompt_id(
    id: &wire::QueuedPromptId,
) -> Result<domain::QueuedPromptId, ApiError> {
    parse_uuid_id(id.as_str(), "queued prompt")
}

/// Domain agent id → wire.
#[must_use]
pub(crate) fn agent_id_out(id: domain::AgentId) -> wire::AgentId {
    wire::AgentId::new(id.to_string())
}

/// Domain project id → wire.
#[must_use]
pub(crate) fn project_id_out(id: domain::ProjectId) -> wire::ProjectId {
    wire::ProjectId::new(id.to_string())
}

/// Domain attachment id → wire.
#[must_use]
pub(crate) fn attachment_id_out(id: domain::AttachmentId) -> wire::AttachmentId {
    wire::AttachmentId::new(id.to_string())
}

fn parse_uuid_id<T: std::str::FromStr>(raw: &str, label: &str) -> Result<T, ApiError> {
    raw.parse().map_err(|_| ApiError {
        code: ErrorCode::BadRequest,
        message: format!("invalid {label} id `{raw}`"),
    })
}
