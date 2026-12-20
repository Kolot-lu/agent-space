//! Mailbox message DTOs.

use kas_domain::{self as domain};
use kas_protocol::{self as wire, Message, MessageKind, Recipient, Sender};

use super::time::unix_millis;

/// Maps a domain message to the wire DTO.
#[must_use]
pub(crate) fn message(message: &domain::Message) -> Message {
    Message {
        id: wire::MessageId::new(message.id().to_string()),
        project_id: wire::ProjectId::new(message.project_id().to_string()),
        from: sender(message.from()),
        to: match message.to() {
            domain::Recipient::Agent { id } => Recipient::Agent {
                id: wire::AgentId::new(id.to_string()),
            },
            domain::Recipient::Role { name } => Recipient::Role {
                name: name.as_str().to_owned(),
            },
            domain::Recipient::Broadcast => Recipient::Broadcast,
        },
        kind: match message.kind() {
            domain::MessageKind::Question => MessageKind::Question,
            domain::MessageKind::Answer => MessageKind::Answer,
            domain::MessageKind::Handoff => MessageKind::Handoff,
            domain::MessageKind::ContractChanged => MessageKind::ContractChanged,
            domain::MessageKind::Note => MessageKind::Note,
        },
        subject: message.subject().to_owned(),
        body: message.body().to_owned(),
        reply_to: message
            .reply_to()
            .map(|id| wire::MessageId::new(id.to_string())),
        created_at: unix_millis(message.created_at()),
        read_at: message.read_at().map(unix_millis),
    }
}

/// Maps a domain sender onto the wire DTO.
#[must_use]
pub(crate) fn sender(from: &domain::Sender) -> Sender {
    match from {
        domain::Sender::Agent { id } => Sender::Agent {
            id: wire::AgentId::new(id.to_string()),
        },
        domain::Sender::User => Sender::User,
        domain::Sender::System => Sender::System,
    }
}
