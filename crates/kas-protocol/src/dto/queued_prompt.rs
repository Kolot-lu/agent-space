//! Prompts queued behind an agent's running turn.

use crate::ids::{AgentId, AttachmentId, QueuedPromptId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A message waiting for the agent's running turn to end; editable until it is sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct QueuedPromptDto {
    /// Prompt id.
    pub id: QueuedPromptId,
    /// Target agent.
    pub agent: AgentId,
    /// Message text (may be empty when attachments carry the message).
    pub text: String,
    /// Attachment ids sent with the message.
    pub attachments: Vec<AttachmentId>,
    /// When it was queued.
    pub created_at: UnixMillis,
}
