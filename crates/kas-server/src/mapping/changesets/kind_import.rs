//! Secret kinds (legacy import, agent proposals) and copy-attachment mapping helpers.

use crate::mapping::ids::{parse_attachment_id, parse_repo_id};
use kas_domain::{ChangeKind, SecretImportItem, is_repo_relative_target};
use kas_protocol::{self as wire, ApiError, ChangeKindDto, EnvImportItemDto, ErrorCode};
use std::path::{Path, PathBuf};

pub(super) fn copy_in(
    attachment: &wire::AttachmentId,
    name: String,
    repo: &wire::RepoId,
    target: String,
    overwrite: bool,
) -> Result<ChangeKind, ApiError> {
    if !is_repo_relative_target(Path::new(&target)) {
        return Err(ApiError {
            code: ErrorCode::BadRequest,
            message: "CopyAttachment target must be relative to the repo".into(),
        });
    }
    Ok(ChangeKind::CopyAttachment {
        attachment: parse_attachment_id(attachment)?,
        name,
        repo: parse_repo_id(repo)?,
        target: PathBuf::from(target),
        overwrite,
    })
}

pub(super) fn import_item_out(item: &SecretImportItem) -> EnvImportItemDto {
    EnvImportItemDto {
        name: item.name.as_str().to_owned(),
        description: item.description.clone(),
    }
}

/// A proposed secret: names only, the value stays in the vault.
pub(super) fn proposed_secret_out(kind: &ChangeKind) -> ChangeKindDto {
    let ChangeKind::ProposeSecret {
        name,
        description,
        scope,
        env,
        existing,
        ..
    } = kind
    else {
        return super::kind::kind_out(kind);
    };
    ChangeKindDto::ProposeSecret {
        name: name.as_str().to_owned(),
        description: description.clone(),
        scope: crate::mapping::secrets::scope_out(*scope),
        env: env.as_str().to_owned(),
        existing: existing.map(|id| wire::SecretId::new(id.to_string())),
    }
}
