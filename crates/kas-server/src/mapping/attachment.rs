//! Domain attachment records → wire attachment DTOs.

use super::time::unix_millis;
use kas_domain::{self as domain, AttachmentKind as DomainKind};
use kas_protocol::{AttachmentDto, AttachmentKind};

/// Maps a domain attachment onto the wire DTO.
#[must_use]
pub(crate) fn attachment(att: &domain::Attachment) -> AttachmentDto {
    AttachmentDto {
        id: super::ids::attachment_id_out(att.id()),
        name: att.name().to_owned(),
        mime: att.mime().to_owned(),
        kind: attachment_kind(att.kind()),
        size: att.size(),
        created_at: unix_millis(att.created_at()),
    }
}

fn attachment_kind(kind: DomainKind) -> AttachmentKind {
    match kind {
        DomainKind::Image => AttachmentKind::Image,
        DomainKind::Text => AttachmentKind::Text,
        DomainKind::Other => AttachmentKind::Other,
    }
}
