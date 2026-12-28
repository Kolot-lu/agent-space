//! Secrets that agents propose: the value waits in a vault slot until the user decides.
//!
//! The value never enters the changeset, its feed line or its events. Approve creates the
//! secret (or replaces the value of the existing one) from the slot; reject or undo deletes it.

use super::ChangesetTargets;
use super::service::ChangesetService;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{
    ChangeAuthor, ChangeKind, Changeset, PendingSecretId, ProjectId, SecretEnv, SecretId,
    SecretName, SecretScope, SecretValue, UndoData, normalize_secret_description,
};

/// A secret proposed by an agent. The value travels separately and never lands here.
#[derive(Debug, Clone)]
pub struct SecretProposal {
    /// Variable name.
    pub name: SecretName,
    /// What the value is for.
    pub description: String,
    /// Project or one repository.
    pub scope: SecretScope,
    /// Environment label.
    pub env: SecretEnv,
    /// Why it is proposed; a default line when `None`.
    pub reason: Option<String>,
}

impl ChangesetService {
    /// Stores `value` in a pending vault slot and proposes one Sensitive item for it. A secret
    /// with the same scope, env and name gets a new value; otherwise a new secret is created.
    ///
    /// # Errors
    /// Missing project or repo, a too-long description, vault or storage failures.
    pub async fn propose_secret(
        &self,
        project: ProjectId,
        author: ChangeAuthor,
        proposal: SecretProposal,
        value: SecretValue,
    ) -> AppResult<Changeset> {
        let secrets = &self.targets.secrets;
        let description = normalize_secret_description(proposal.description)?;
        let existing = secrets
            .find_same(project, proposal.scope, &proposal.env, &proposal.name)
            .await?
            .map(|secret| secret.id());
        let reason = if let Some(text) = proposal.reason {
            text
        } else {
            let what = if existing.is_some() {
                "a new value for secret"
            } else {
                "secret"
            };
            format!(
                "{} proposes {what} {}",
                self.who(&author).await?,
                proposal.name
            )
        };
        let pending = secrets.stash_pending(value).await?;
        let kind = ChangeKind::ProposeSecret {
            name: proposal.name,
            description,
            scope: proposal.scope,
            env: proposal.env,
            pending,
            existing,
        };
        let opened = self.open_sheet(project, author, reason, vec![kind]).await;
        if opened.is_err() {
            secrets.drop_pending(pending).await?;
        }
        opened
    }

    async fn who(&self, author: &ChangeAuthor) -> AppResult<String> {
        Ok(match author {
            ChangeAuthor::Agent { agent } => match self.deps.agents.get(*agent).await? {
                Some(found) => format!("Agent {}", found.name()),
                None => "An agent".to_owned(),
            },
            ChangeAuthor::User => "You".to_owned(),
            ChangeAuthor::Client { name } => name.clone(),
            ChangeAuthor::System => "Kolot Agent Space".to_owned(),
        })
    }
}

/// Creates the secret, or swaps in the new value and keeps the old one in the slot for undo.
pub(super) async fn apply_proposed(
    targets: &ChangesetTargets,
    project: ProjectId,
    kind: &ChangeKind,
) -> AppResult<Option<UndoData>> {
    let ChangeKind::ProposeSecret {
        name,
        description,
        scope,
        env,
        pending,
        existing,
    } = kind
    else {
        return Ok(None);
    };
    let secrets = &targets.secrets;
    let value = secrets.pending_value(*pending).await?.ok_or_else(|| {
        AppError::Validation("the proposed value is gone; ask the agent to propose it again".into())
    })?;
    let undo = match existing {
        None => {
            let new = crate::NewSecret {
                name: name.clone(),
                description: description.clone(),
                scope: *scope,
                env: env.clone(),
                roles: None,
            };
            let created = secrets.create(project, new, value).await?;
            secrets.drop_pending(*pending).await?;
            UndoData::DeleteSecrets {
                secrets: vec![created.id()],
            }
        }
        Some(id) => {
            let previous = secrets.resolve_value(project, *id).await?;
            secrets
                .rotate(ProjectScope::Project(project), *id, value)
                .await?;
            match previous {
                Some(old) => secrets.put_pending(*pending, old).await?,
                None => secrets.drop_pending(*pending).await?,
            }
            UndoData::SecretValue {
                secret: *id,
                saved: *pending,
            }
        }
    };
    secrets.refresh_redaction(project);
    Ok(Some(undo))
}

/// Puts back the value a proposal replaced and deletes its slot.
pub(super) async fn undo_value(
    targets: &ChangesetTargets,
    project: ProjectId,
    secret: SecretId,
    saved: PendingSecretId,
) -> AppResult<()> {
    let secrets = &targets.secrets;
    if let Some(old) = secrets.pending_value(saved).await? {
        secrets
            .rotate(ProjectScope::Project(project), secret, old)
            .await?;
    }
    secrets.drop_pending(saved).await
}

/// Deletes the slot of a rejected proposal.
pub(super) async fn drop_rejected(
    targets: &ChangesetTargets,
    project: ProjectId,
    kind: &ChangeKind,
) -> AppResult<()> {
    if let ChangeKind::ProposeSecret { pending, .. } = kind {
        targets.secrets.drop_pending(*pending).await?;
        targets.secrets.refresh_redaction(project);
    }
    Ok(())
}
