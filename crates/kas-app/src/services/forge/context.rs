//! Per-cycle view of one connected project: mapped repos, credentials and redaction.

use super::service::ForgeService;
use crate::ports::{ForgeAuth, ForgeClient, ForgePr, PushAuth};
use crate::{AppError, AppResult};
use kas_domain::{
    ForgeConnection, ForgeKind, ForgeLinkId, ForgeSettings, ForgeSlug, Project, ProjectId,
    Redactor, RepoId, RoleName,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use url::Url;

/// A repo that takes part in the forge integration.
#[derive(Debug, Clone)]
pub(super) struct MappedRepo {
    pub(super) repo: RepoId,
    pub(super) name: String,
    pub(super) slug: ForgeSlug,
    pub(super) default_branch: String,
    pub(super) roles: Vec<RoleName>,
}

/// Everything one poll cycle or approve needs. Dropped at the end of the cycle.
pub(super) struct Ctx {
    pub(super) project: Project,
    pub(super) settings: ForgeSettings,
    pub(super) client: Arc<dyn ForgeClient>,
    pub(super) auth: ForgeAuth,
    pub(super) repos: Vec<MappedRepo>,
    redactor: Option<Arc<Redactor>>,
    prs: Mutex<HashMap<ForgeLinkId, ForgePr>>,
}

impl Ctx {
    /// Remembers the pull request fetched for `link` in this cycle.
    pub(super) fn remember_pr(&self, link: ForgeLinkId, pr: ForgePr) {
        crate::services::lock(&self.prs).insert(link, pr);
    }

    /// Pull request fetched for `link` earlier in this cycle.
    pub(super) fn cached_pr(&self, link: ForgeLinkId) -> Option<ForgePr> {
        crate::services::lock(&self.prs).get(&link).cloned()
    }

    pub(super) fn id(&self) -> ProjectId {
        self.project.id()
    }

    pub(super) fn mapped(&self, repo: RepoId) -> Option<&MappedRepo> {
        self.repos.iter().find(|item| item.repo == repo)
    }

    /// Credentials for `git push` over https.
    pub(super) fn push_auth(&self) -> PushAuth {
        PushAuth {
            username: push_username(self.auth.kind).to_owned(),
            token: self.auth.token.clone(),
        }
    }

    /// Removes every project secret value and the connection token from `text`.
    pub(super) fn scrub(&self, text: &str) -> String {
        let mut out = match &self.redactor {
            Some(redactor) => redactor.redact(text).into_owned(),
            None => text.to_owned(),
        };
        let token = self.auth.token.expose();
        if !token.is_empty() {
            out = out.replace(token, "[redacted]");
        }
        out
    }

    /// Same error kind with its text scrubbed.
    pub(super) fn scrub_error(&self, err: &AppError) -> AppError {
        let text = self.scrub(&err.to_string());
        match err {
            AppError::Busy(_) => AppError::Busy(text),
            AppError::Validation(_) => AppError::Validation(text),
            AppError::Storage(_) => AppError::Storage(text),
            _ => AppError::Runtime(text),
        }
    }
}

impl ForgeService {
    /// Builds the context for a connected project; `None` when not connected.
    pub(super) async fn load_ctx(&self, project: ProjectId) -> AppResult<Option<Ctx>> {
        let project = crate::services::lookup::load_project(&self.deps, project).await?;
        let settings = project.forge().clone();
        let Some(conn) = settings.connection() else {
            return Ok(None);
        };
        let token = self
            .secrets
            .resolve_value(project.id(), conn.token())
            .await?
            .ok_or_else(|| AppError::Validation("the forge token secret is missing".into()))?;
        let auth = ForgeAuth {
            kind: conn.kind(),
            api_base: conn.api_base().clone(),
            token,
        };
        let redactor = match self.deps.redaction.get() {
            Some(cache) => cache.ensure(project.id()).await.ok(),
            None => None,
        };
        let repos = mapped_repos(&project, &settings, conn);
        Ok(Some(Ctx {
            client: self.clients.get(conn.kind()),
            project,
            settings,
            auth,
            repos,
            redactor,
            prs: Mutex::new(HashMap::new()),
        }))
    }
}

fn push_username(kind: ForgeKind) -> &'static str {
    match kind {
        ForgeKind::GitHub => "x-access-token",
        ForgeKind::GitLab => "oauth2",
    }
}

/// Every repo of `project` with its forge slug, when it has one.
pub(super) fn slugs(
    project: &Project,
    settings: &ForgeSettings,
    conn: Option<&ForgeConnection>,
) -> Vec<(RepoId, Option<ForgeSlug>)> {
    let host = conn.map(|item| web_host(item.api_base()));
    project
        .repos()
        .iter()
        .map(|repo| {
            let mapped = settings
                .repos()
                .iter()
                .find(|item| item.repo() == repo.id())
                .map(|item| item.slug().clone())
                .or_else(|| {
                    let remote = repo.remote()?;
                    if host
                        .as_ref()
                        .is_some_and(|want| remote_host(remote).as_ref() != Some(want))
                    {
                        return None;
                    }
                    ForgeSlug::parse_remote(remote).ok()
                });
            (repo.id(), mapped)
        })
        .collect()
}

fn mapped_repos(
    project: &Project,
    settings: &ForgeSettings,
    conn: &ForgeConnection,
) -> Vec<MappedRepo> {
    let slugs = slugs(project, settings, Some(conn));
    project
        .repos()
        .iter()
        .filter_map(|repo| {
            let slug = slugs
                .iter()
                .find(|(id, _)| *id == repo.id())
                .and_then(|(_, slug)| slug.clone())?;
            Some(MappedRepo {
                repo: repo.id(),
                name: repo.name().as_str().to_owned(),
                slug,
                default_branch: repo.default_branch().to_owned(),
                roles: repo.roles().to_vec(),
            })
        })
        .collect()
}

/// Web host of the forge for an API base (`api.github.com` serves `github.com`).
pub(super) fn web_host(api_base: &Url) -> String {
    let host = api_base.host_str().unwrap_or_default().to_ascii_lowercase();
    if host == "api.github.com" {
        return "github.com".into();
    }
    host
}

/// Lowercase host of an https or ssh git remote.
pub(super) fn remote_host(remote: &str) -> Option<String> {
    let trimmed = remote.trim();
    let rest = match trimmed.split_once("://") {
        Some((_, rest)) => rest.split('/').next()?,
        None => trimmed.split(':').next()?,
    };
    let host = rest.rsplit('@').next()?;
    let host = host.split(':').next()?;
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

/// `https://<web host>/<slug>.git`, never carrying credentials.
pub(super) fn push_url(api_base: &Url, slug: &ForgeSlug) -> String {
    let port = api_base
        .port()
        .map_or_else(String::new, |port| format!(":{port}"));
    format!("https://{}{port}/{slug}.git", web_host(api_base))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(text: &str) -> Url {
        Url::parse(text).expect("url")
    }

    #[test]
    fn push_url_uses_web_host_without_credentials() {
        let slug = ForgeSlug::new("acme/app").expect("slug");
        assert_eq!(
            push_url(&base("https://api.github.com"), &slug),
            "https://github.com/acme/app.git"
        );
        assert_eq!(
            push_url(&base("https://git.example.com/api/v4"), &slug),
            "https://git.example.com/acme/app.git"
        );
        assert!(!push_url(&base("https://api.github.com"), &slug).contains('@'));
    }

    #[test]
    fn remote_host_reads_https_and_ssh_forms() {
        assert_eq!(
            remote_host("https://github.com/acme/app.git").as_deref(),
            Some("github.com")
        );
        assert_eq!(
            remote_host("git@github.com:acme/app.git").as_deref(),
            Some("github.com")
        );
        assert_eq!(
            remote_host("ssh://git@git.example.com:2222/acme/app.git").as_deref(),
            Some("git.example.com")
        );
        assert_eq!(
            remote_host("https://user@Host.example/a/b").as_deref(),
            Some("host.example")
        );
    }
}
