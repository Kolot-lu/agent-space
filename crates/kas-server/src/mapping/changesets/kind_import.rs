//! Import-secrets and copy-attachment kind mapping helpers.

use super::kind::invalid;
use crate::mapping::ids::{parse_attachment_id, parse_repo_id};
use kas_domain::{ChangeKind, SecretEnv, SecretImportItem, SecretName, is_repo_relative_target};
use kas_protocol::{self as wire, ApiError, EnvImportItemDto, ErrorCode};
use std::path::{Component, Path, PathBuf};

pub(super) fn import_in(
    repo: &wire::RepoId,
    relative: String,
    env: String,
    items: Vec<EnvImportItemDto>,
    delete_source: bool,
) -> Result<ChangeKind, ApiError> {
    reject_escape(&relative)?;
    Ok(ChangeKind::ImportSecrets {
        repo: parse_repo_id(repo)?,
        relative: PathBuf::from(relative),
        env: SecretEnv::new(env).map_err(|err| invalid(&err))?,
        items: items
            .into_iter()
            .map(|item| {
                Ok(SecretImportItem {
                    name: SecretName::new(item.name).map_err(|err| invalid(&err))?,
                    description: item.description,
                })
            })
            .collect::<Result<_, _>>()?,
        delete_source,
    })
}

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

fn reject_escape(relative: &str) -> Result<(), ApiError> {
    for part in Path::new(relative).components() {
        match part {
            Component::RootDir | Component::Prefix(_) | Component::ParentDir => {
                return Err(ApiError {
                    code: ErrorCode::BadRequest,
                    message: "ImportSecrets path must be relative to the repo".into(),
                });
            }
            Component::CurDir | Component::Normal(_) => {}
        }
    }
    Ok(())
}
