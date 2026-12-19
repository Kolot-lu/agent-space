//! Mailbox tool argument structs.

use schemars::JsonSchema;
use serde::Deserialize;

/// `send_message` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SendMessageArgs {
    /// Recipient: agent uuid, `agent:<uuid>`, `role:<name>`, or `broadcast`.
    pub to: String,
    /// Message kind: question, answer, handoff, `contract_changed`, note.
    pub kind: String,
    /// Subject line.
    pub subject: String,
    /// Body text.
    pub body: String,
}

/// `read_inbox` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ReadInboxArgs {
    /// When true, only unread messages.
    #[serde(default)]
    pub unread_only: bool,
}

/// `list_messages` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ListMessagesArgs {
    /// Maximum number of messages (default 50, max 500).
    #[serde(default)]
    pub limit: Option<u32>,
}
