//! Chat attachment metadata stored with a project.

use crate::{AttachmentId, DomainError, ProjectId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

const NAME_MAX_CHARS: usize = 255;
const SHA256_HEX_LEN: usize = 64;

/// How a stored attachment should be delivered to an agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentKind {
    /// Raster image (`image/png`, `image/jpeg`, `image/gif`, `image/webp`).
    Image,
    /// Text the agent can read (`text/*` and selected structured types).
    Text,
    /// Any other media type.
    Other,
}

impl AttachmentKind {
    /// Classifies `mime` (type/subtype, parameters ignored) into a delivery kind.
    #[must_use]
    pub fn from_mime(mime: &str) -> Self {
        let essence = mime_essence(mime);
        if is_image_mime(&essence) {
            Self::Image
        } else if is_text_mime(&essence) {
            Self::Text
        } else {
            Self::Other
        }
    }
}

/// File attached to an agent chat or mailbox message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    id: AttachmentId,
    project: ProjectId,
    name: String,
    mime: String,
    size: u64,
    sha256: String,
    created_at: OffsetDateTime,
}

impl Attachment {
    /// Creates an attachment after validating name, size and content hash.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the name, hash or size fails its rule.
    pub fn new(
        id: AttachmentId,
        project: ProjectId,
        name: String,
        mime: String,
        size: u64,
        sha256: String,
        created_at: OffsetDateTime,
    ) -> Result<Self, DomainError> {
        validate_attachment_name(&name)?;
        validate_sha256(&sha256)?;
        if size == 0 {
            return Err(DomainError::Invalid {
                field: "size",
                reason: "must be greater than zero",
            });
        }
        Ok(Self {
            id,
            project,
            name,
            mime,
            size,
            sha256,
            created_at,
        })
    }

    /// Attachment identifier.
    #[must_use]
    pub fn id(&self) -> AttachmentId {
        self.id
    }

    /// Owning project.
    #[must_use]
    pub fn project(&self) -> ProjectId {
        self.project
    }

    /// File name (no path separators).
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Media type.
    #[must_use]
    pub fn mime(&self) -> &str {
        &self.mime
    }

    /// Delivery kind derived from [`Self::mime`].
    #[must_use]
    pub fn kind(&self) -> AttachmentKind {
        AttachmentKind::from_mime(&self.mime)
    }

    /// Size in bytes.
    #[must_use]
    pub fn size(&self) -> u64 {
        self.size
    }

    /// Lowercase hex SHA-256 of the file bytes.
    #[must_use]
    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    /// Creation time.
    #[must_use]
    pub fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }
}

fn mime_essence(mime: &str) -> String {
    mime.split(';')
        .next()
        .unwrap_or(mime)
        .trim()
        .to_ascii_lowercase()
}

fn is_image_mime(essence: &str) -> bool {
    matches!(
        essence,
        "image/png" | "image/jpeg" | "image/gif" | "image/webp"
    )
}

fn is_text_mime(essence: &str) -> bool {
    essence.starts_with("text/")
        || matches!(
            essence,
            "application/json" | "application/xml" | "application/yaml" | "application/toml"
        )
}

fn validate_attachment_name(name: &str) -> Result<(), DomainError> {
    let len = name.chars().count();
    if len == 0 {
        return Err(DomainError::Invalid {
            field: "name",
            reason: "must not be empty",
        });
    }
    if len > NAME_MAX_CHARS {
        return Err(DomainError::Invalid {
            field: "name",
            reason: "must be at most 255 characters",
        });
    }
    if name.contains('/') || name.contains('\\') || name.contains('\0') {
        return Err(DomainError::Invalid {
            field: "name",
            reason: "must not contain '/', '\\' or NUL",
        });
    }
    if name == "." || name == ".." {
        return Err(DomainError::Invalid {
            field: "name",
            reason: "must not be '.' or '..'",
        });
    }
    Ok(())
}

fn validate_sha256(sha256: &str) -> Result<(), DomainError> {
    let valid = sha256.len() == SHA256_HEX_LEN
        && sha256
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase());
    if valid {
        return Ok(());
    }
    Err(DomainError::Invalid {
        field: "sha256",
        reason: "must be 64 lowercase hex characters",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    const HASH: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    fn sample(name: &str, size: u64, sha256: &str) -> Result<Attachment, DomainError> {
        Attachment::new(
            AttachmentId::from_uuid(Uuid::nil()),
            ProjectId::from_uuid(Uuid::nil()),
            name.into(),
            "text/plain".into(),
            size,
            sha256.into(),
            OffsetDateTime::UNIX_EPOCH,
        )
    }

    #[test]
    fn name_validation_table() {
        let cases: &[(&str, bool)] = &[
            ("shot.png", true),
            ("a", true),
            ("notes.md", true),
            ("", false),
            (".", false),
            ("..", false),
            ("a/b", false),
            ("a\\b", false),
            ("nul\0byte", false),
        ];
        for (name, ok) in cases {
            let result = sample(name, 1, HASH);
            assert_eq!(result.is_ok(), *ok, "name {name:?}");
        }
        assert!(sample(&"n".repeat(255), 1, HASH).is_ok());
        assert!(sample(&"n".repeat(256), 1, HASH).is_err());
    }

    #[test]
    fn rejects_bad_hash_and_zero_size() {
        assert!(sample("a.txt", 0, HASH).is_err());
        assert!(sample("a.txt", 1, "abc").is_err());
        assert!(
            sample(
                "a.txt",
                1,
                "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
            )
            .is_err()
        );
        assert!(sample("a.txt", 1, HASH).is_ok());
    }

    #[test]
    fn from_mime_table() {
        let cases: &[(&str, AttachmentKind)] = &[
            ("image/png", AttachmentKind::Image),
            ("image/jpeg", AttachmentKind::Image),
            ("image/gif", AttachmentKind::Image),
            ("image/webp", AttachmentKind::Image),
            ("IMAGE/PNG; charset=binary", AttachmentKind::Image),
            ("text/plain", AttachmentKind::Text),
            ("text/markdown", AttachmentKind::Text),
            ("application/json", AttachmentKind::Text),
            ("application/xml", AttachmentKind::Text),
            ("application/yaml", AttachmentKind::Text),
            ("application/toml", AttachmentKind::Text),
            ("application/pdf", AttachmentKind::Other),
            ("application/octet-stream", AttachmentKind::Other),
            ("image/svg+xml", AttachmentKind::Other),
        ];
        for (mime, kind) in cases {
            assert_eq!(AttachmentKind::from_mime(mime), *kind, "mime {mime}");
        }
    }
}
