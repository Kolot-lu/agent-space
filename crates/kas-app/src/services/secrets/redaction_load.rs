//! Loads the values a project redactor masks, waiting for the vault when the project has any.

use super::off_worker;
use super::redaction::SecretRedaction;
use crate::AppResult;
use kas_domain::{ChangeKind, ItemStatus, ProjectId, SecretId, SecretKey, SecretName, SecretValue};
use std::time::Duration;

/// How many recent changesets are searched for proposed secret values.
const PENDING_SCAN: u32 = 100;
/// Longest pause between attempts to open a vault that failed to open.
const MAX_RETRY: Duration = Duration::from_secs(60);

/// One value the redactor needs: its name, vault key and metadata id (`None` for proposals).
struct Wanted {
    name: SecretName,
    key: SecretKey,
    id: Option<SecretId>,
}

impl SecretRedaction {
    /// Every stored and proposed value of `project`. Waits for the vault only when there is one.
    pub(super) async fn load_pairs(
        &self,
        project: ProjectId,
    ) -> AppResult<Vec<(SecretName, SecretValue)>> {
        let wanted = self.wanted(project).await?;
        if wanted.is_empty() {
            return Ok(Vec::new());
        }
        self.vault_ready().await;
        let found = off_worker(&self.store, move |store| {
            Ok(wanted
                .into_iter()
                .map(|item| {
                    let value = store.get_loaded(&item.key).ok().flatten();
                    (item, value)
                })
                .collect::<Vec<_>>())
        })
        .await?;
        let mut pairs = Vec::with_capacity(found.len());
        for (item, value) in found {
            match (value, item.id) {
                (Some(value), _) => pairs.push((item.name, value)),
                (None, Some(id)) => self.note_missing(id, item.name.as_str()),
                (None, None) => {}
            }
        }
        Ok(pairs)
    }

    async fn wanted(&self, project: ProjectId) -> AppResult<Vec<Wanted>> {
        let mut wanted: Vec<Wanted> = self
            .secrets
            .list_by_project(project)
            .await?
            .into_iter()
            .map(|secret| Wanted {
                name: secret.name().clone(),
                key: secret.key(),
                id: Some(secret.id()),
            })
            .collect();
        let Some(changesets) = self.changesets.get() else {
            return Ok(wanted);
        };
        for sheet in changesets
            .list_by_project(project, false, PENDING_SCAN)
            .await?
        {
            for item in sheet.items() {
                let waiting = matches!(
                    item.status(),
                    ItemStatus::Pending | ItemStatus::Failed { .. }
                );
                if let (true, ChangeKind::ProposeSecret { name, pending, .. }) =
                    (waiting, item.kind())
                {
                    wanted.push(Wanted {
                        name: name.clone(),
                        key: SecretKey::pending(*pending),
                        id: None,
                    });
                }
            }
        }
        Ok(wanted)
    }

    /// Returns once the vault is open. Opens it if nothing else has; a failed attempt is
    /// retried with a growing pause, so writes wait rather than go out unmasked.
    async fn vault_ready(&self) {
        let mut pause = Duration::from_secs(1);
        loop {
            if self.store.is_open() {
                return;
            }
            let opened = self
                .opening
                .get_or_try_init(|| off_worker(&self.store, |store| store.unlock()))
                .await;
            match opened {
                Ok(()) => return,
                Err(err) => {
                    tracing::warn!(%err, "secrets: vault did not open; redacted writes wait");
                    tokio::time::sleep(pause).await;
                    pause = (pause * 2).min(MAX_RETRY);
                }
            }
        }
    }

    fn note_missing(&self, id: SecretId, name: &str) {
        if crate::services::lock(&self.missing_logged).insert(id) {
            tracing::warn!(secret = %id, name, "secret value missing; skipped for redaction");
        }
    }
}
