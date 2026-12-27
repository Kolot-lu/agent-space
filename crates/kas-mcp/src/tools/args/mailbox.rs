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
    /// Attachment ids in this project to forward with the message.
    #[serde(default)]
    pub attachments: Vec<String>,
    /// What the message is about, so the user can act on it from the message:
    /// `changeset:<id>`, `rule:<id>`, `rule_proposals`, `question:<id>`, `page:secrets` or
    /// `page:repositories`. Ids must belong to this project.
    #[serde(default)]
    pub target: Option<String>,
}

/// `list_attachments` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ListAttachmentsArgs {
    /// Maximum number of attachments (default 20, max 100).
    #[serde(default)]
    pub limit: Option<u32>,
}

/// `get_attachment` and `unpack_attachment` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct GetAttachmentArgs {
    /// Attachment id in the caller's project.
    pub id: String,
    /// Repo-relative folder to copy into. Coordinator only; omitted keeps unpack-only.
    #[serde(default)]
    pub target: Option<String>,
    /// Repo id when the project has several repos. Used only with `target`.
    #[serde(default)]
    pub repo: Option<String>,
}

/// `read_inbox` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ReadInboxArgs {
    /// When true, only unread messages.
    #[serde(default)]
    pub unread_only: bool,
    /// Return only this message of yours, in full.
    #[serde(default)]
    pub id: Option<String>,
    /// Continue a long inbox after this message id.
    #[serde(default)]
    pub after: Option<String>,
}

/// `list_messages` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ListMessagesArgs {
    /// Return only this message of the project, in full.
    #[serde(default)]
    pub id: Option<String>,
    /// Maximum number of messages (default 50, max 500).
    #[serde(default)]
    pub limit: Option<u32>,
}
