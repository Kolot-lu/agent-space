//! Mailbox message DTOs.

use kas_domain::{self as domain};
use kas_protocol::{
    self as wire, Message, MessageKind, MessagePageDto, MessageTargetDto, Recipient, Sender,
};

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
        target: message.target().map(target),
    }
}

/// Maps a domain message target onto the wire DTO.
fn target(target: domain::MessageTarget) -> MessageTargetDto {
    match target {
        domain::MessageTarget::Changeset { id } => MessageTargetDto::Changeset {
            id: wire::ChangesetId::new(id.to_string()),
        },
        domain::MessageTarget::Rule { id } => MessageTargetDto::Rule {
            id: wire::MemoryRecordId::new(id.to_string()),
        },
        domain::MessageTarget::RuleProposals => MessageTargetDto::RuleProposals,
        domain::MessageTarget::Question { id } => MessageTargetDto::Question {
            id: wire::QuestionId::new(id.to_string()),
        },
        domain::MessageTarget::Page { page } => MessageTargetDto::Page {
            page: match page {
                domain::MessagePage::Secrets => MessagePageDto::Secrets,
                domain::MessagePage::Repositories => MessagePageDto::Repositories,
            },
        },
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

#[cfg(test)]
mod tests {
    use super::*;
    use time::OffsetDateTime;
    use uuid::Uuid;

    fn sample(target: Option<domain::MessageTarget>) -> domain::Message {
        domain::Message::new(
            domain::MessageId::from_uuid(Uuid::nil()),
            domain::ProjectId::from_uuid(Uuid::nil()),
            domain::Sender::System,
            domain::Recipient::Broadcast,
            domain::MessageKind::Note,
            "subject".into(),
            "body".into(),
            None,
            OffsetDateTime::UNIX_EPOCH,
        )
        .unwrap()
        .with_target(target)
    }

    #[test]
    fn target_maps_to_the_wire_and_is_omitted_when_absent() {
        let id = Uuid::from_u128(7);
        let wire = message(&sample(Some(domain::MessageTarget::Rule {
            id: domain::MemoryRecordId::from_uuid(id),
        })));
        assert_eq!(
            wire.target,
            Some(MessageTargetDto::Rule {
                id: wire::MemoryRecordId::new(id.to_string())
            })
        );
        let page = message(&sample(Some(domain::MessageTarget::Page {
            page: domain::MessagePage::Repositories,
        })));
        assert_eq!(
            page.target,
            Some(MessageTargetDto::Page {
                page: MessagePageDto::Repositories
            })
        );
        let plain = message(&sample(None));
        assert_eq!(plain.target, None);
        let json = serde_json::to_string(&plain).unwrap();
        assert!(!json.contains("target"));
    }
}
