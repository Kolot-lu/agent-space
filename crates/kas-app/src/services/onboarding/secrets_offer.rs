//! Decide which `.env` files onboarding offers for a secrets import. Key names only.

use crate::services::secrets::is_imported;
use kas_domain::{
    ChangeKind, EnvFileFound, EnvSkipReason, RepoId, Secret, SecretEnv, SecretImportItem,
    SecretName,
};

/// Pushes one pending import per offered file and marks every file offered or skipped.
///
/// Keys already in the vault for the same repo and environment are left out, and so are keys
/// with an empty value (the findings list them in `empty_keys`). Keys that wait in
/// an earlier pending import are offered again, so the changeset the user opens always lists
/// them; approving a key twice skips it. Returns the number of key names that are not valid.
pub(super) fn offer_secrets(
    repo: RepoId,
    env_files: &mut [EnvFileFound],
    imported: &[Secret],
    kinds: &mut Vec<ChangeKind>,
) -> usize {
    let mut dropped: usize = 0;
    for file in env_files.iter_mut() {
        let (offer, invalid) = offer_one(repo, file, imported);
        dropped = dropped.saturating_add(invalid);
        match offer {
            Ok(kind) => {
                file.offered = true;
                file.skip_reason = None;
                kinds.push(kind);
            }
            Err(reason) => {
                file.offered = false;
                file.skip_reason = Some(reason);
            }
        }
    }
    dropped
}

fn offer_one(
    repo: RepoId,
    file: &EnvFileFound,
    imported: &[Secret],
) -> (Result<ChangeKind, EnvSkipReason>, usize) {
    if file.example {
        return (Err(EnvSkipReason::Example), 0);
    }
    if file.keys.is_empty() {
        let reason = if file.empty_keys.is_empty() {
            EnvSkipReason::NoKeys
        } else {
            EnvSkipReason::EmptyValues
        };
        return (Err(reason), 0);
    }
    let Ok(env) = SecretEnv::new(file.env.clone()) else {
        return (Err(EnvSkipReason::InvalidEnv), 0);
    };
    let mut items = Vec::new();
    let mut invalid = 0_usize;
    for key in &file.keys {
        let Ok(name) = SecretName::new(key.clone()) else {
            invalid += 1;
            continue;
        };
        if is_imported(imported, repo, &env, name.as_str()) {
            continue;
        }
        items.push(SecretImportItem {
            name,
            description: String::new(),
        });
    }
    let outcome = if invalid == file.keys.len() {
        Err(EnvSkipReason::InvalidKeys)
    } else if items.is_empty() {
        Err(EnvSkipReason::AlreadyImported)
    } else {
        Ok(ChangeKind::ImportSecrets {
            repo,
            relative: file.path.clone(),
            env,
            items,
            delete_source: false,
        })
    };
    (outcome, invalid)
}
