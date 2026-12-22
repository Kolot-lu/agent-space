//! Connect, change and disconnect a project's forge, and report repo mapping.

use super::context::slugs;
use super::service::ForgeService;
use crate::ports::ForgeAuth;
use crate::{AppError, AppEvent, AppResult};
use kas_domain::{ForgeConnection, ForgeSettings, ForgeSlug, ProjectId, RepoId};

impl ForgeService {
    /// Forge settings of `project`.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the project is missing, or storage failures.
    pub async fn settings(&self, project: ProjectId) -> AppResult<ForgeSettings> {
        Ok(crate::services::lookup::load_project(&self.deps, project)
            .await?
            .forge()
            .clone())
    }

    /// Validates and stores `settings`; a new or changed connection is verified first and the
    /// account name is stored. Restarts the project's poller.
    ///
    /// # Errors
    /// [`AppError::Validation`] for unknown repos, a missing token secret or a refused token,
    /// [`AppError::Busy`] on forge rate limits, or storage failures.
    pub async fn set_settings(
        &self,
        project: ProjectId,
        settings: ForgeSettings,
    ) -> AppResult<ForgeSettings> {
        let mut entity = crate::services::lookup::load_project(&self.deps, project).await?;
        for map in settings.repos() {
            if !entity.repos().iter().any(|repo| repo.id() == map.repo()) {
                return Err(AppError::Validation(format!(
                    "repository `{}` is not part of this project",
                    map.repo()
                )));
            }
        }
        let verified = self
            .verified(project, entity.forge().connection(), settings)
            .await?;
        entity.set_forge(verified.clone());
        self.deps.projects.save(&entity).await?;
        self.deps
            .bus
            .publish(AppEvent::ProjectSaved { project: entity });
        self.restart(project, verified.connection().is_some());
        Ok(verified)
    }

    /// Removes the connection and stops polling. Links stay.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the project is missing, or storage failures.
    pub async fn disconnect(&self, project: ProjectId) -> AppResult<()> {
        let mut entity = crate::services::lookup::load_project(&self.deps, project).await?;
        let current = entity.forge().clone();
        let cleared = ForgeSettings::from_parts(
            None,
            current.repos().to_vec(),
            current.import_label(),
            current.options(),
        )?;
        entity.set_forge(cleared);
        self.deps.projects.save(&entity).await?;
        self.deps
            .bus
            .publish(AppEvent::ProjectSaved { project: entity });
        self.untrack(project);
        Ok(())
    }

    /// Every repo of the project with the forge slug it maps to, when it has one.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the project is missing, or storage failures.
    pub async fn repo_slugs(
        &self,
        project: ProjectId,
    ) -> AppResult<Vec<(RepoId, Option<ForgeSlug>)>> {
        let entity = crate::services::lookup::load_project(&self.deps, project).await?;
        let settings = entity.forge();
        Ok(slugs(&entity, settings, settings.connection()))
    }

    async fn verified(
        &self,
        project: ProjectId,
        stored: Option<&ForgeConnection>,
        settings: ForgeSettings,
    ) -> AppResult<ForgeSettings> {
        let Some(conn) = settings.connection() else {
            return Ok(settings);
        };
        let unchanged = stored.is_some_and(|old| {
            old.kind() == conn.kind()
                && old.api_base() == conn.api_base()
                && old.token() == conn.token()
                && old.account().is_some()
        });
        if unchanged {
            let mut kept = conn.clone();
            kept.set_account(stored.and_then(|old| old.account().map(str::to_owned)))?;
            return rebuilt(&settings, kept);
        }
        let token = self
            .secrets
            .resolve_value(project, conn.token())
            .await?
            .ok_or_else(|| AppError::Validation("token secret not found in this project".into()))?;
        let secret = token.expose().to_owned();
        let auth = ForgeAuth {
            kind: conn.kind(),
            api_base: conn.api_base().clone(),
            token,
        };
        let account = self
            .clients
            .get(conn.kind())
            .verify(&auth)
            .await
            .map_err(|err| scrub_secret(err, &secret))?;
        let mut connected = conn.clone();
        connected.set_account(Some(account.login))?;
        rebuilt(&settings, connected)
    }

    /// Starts or stops the poller after a settings change.
    fn restart(&self, project: ProjectId, connected: bool) {
        self.untrack(project);
        if connected {
            self.start_poller(project);
        }
    }
}

fn rebuilt(settings: &ForgeSettings, conn: ForgeConnection) -> AppResult<ForgeSettings> {
    Ok(ForgeSettings::from_parts(
        Some(conn),
        settings.repos().to_vec(),
        settings.import_label(),
        settings.options(),
    )?)
}

fn scrub_secret(err: AppError, secret: &str) -> AppError {
    if secret.is_empty() {
        return err;
    }
    let text = err.to_string().replace(secret, "[redacted]");
    match err {
        AppError::Busy(_) => AppError::Busy(text),
        AppError::Validation(_) => AppError::Validation(text),
        _ => AppError::Runtime(text),
    }
}
