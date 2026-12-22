//! Per-project forge connection and import / pull-request options.

use super::options::{ForgeOption, ForgeOptions};
use super::slug::ForgeSlug;
use crate::{DomainError, RepoId, SecretId};
use serde::{Deserialize, Serialize};
use url::Url;

const IMPORT_LABEL_MAX: usize = 50;

/// Supported forge hosts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForgeKind {
    /// GitHub.com or GitHub Enterprise.
    GitHub,
    /// GitLab.com or a self-hosted GitLab.
    GitLab,
}

/// Stored connection: kind, https API base, token secret and optional account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "StoredConnection")]
pub struct ForgeConnection {
    kind: ForgeKind,
    api_base: Url,
    token: SecretId,
    account: Option<String>,
}

/// Unvalidated wire form; loading goes through [`ForgeConnection::restore`].
#[derive(Deserialize)]
struct StoredConnection {
    kind: ForgeKind,
    api_base: Url,
    token: SecretId,
    account: Option<String>,
}

impl TryFrom<StoredConnection> for ForgeConnection {
    type Error = DomainError;

    fn try_from(stored: StoredConnection) -> Result<Self, DomainError> {
        Self::restore(stored.kind, stored.api_base, stored.token, stored.account)
    }
}

impl ForgeConnection {
    /// Builds a connection after checking that `api_base` is https.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `api_base` is not https or has no host.
    pub fn new(kind: ForgeKind, api_base: Url, token: SecretId) -> Result<Self, DomainError> {
        validate_api_base(&api_base)?;
        Ok(Self {
            kind,
            api_base,
            token,
            account: None,
        })
    }

    /// Rebuilds a connection from stored fields.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `api_base` fails [`Self::new`] checks
    /// or `account` is empty.
    pub fn restore(
        kind: ForgeKind,
        api_base: Url,
        token: SecretId,
        account: Option<String>,
    ) -> Result<Self, DomainError> {
        let mut connection = Self::new(kind, api_base, token)?;
        if let Some(account) = account {
            connection.set_account(Some(account))?;
        }
        Ok(connection)
    }

    /// Forge kind.
    #[must_use]
    pub const fn kind(&self) -> ForgeKind {
        self.kind
    }

    /// HTTPS API base URL.
    #[must_use]
    pub fn api_base(&self) -> &Url {
        &self.api_base
    }

    /// Project secret that holds the access token.
    #[must_use]
    pub const fn token(&self) -> SecretId {
        self.token
    }

    /// Login or org shown in the UI after `verify`.
    #[must_use]
    pub fn account(&self) -> Option<&str> {
        self.account.as_deref()
    }

    /// Sets or clears the verified account label.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `account` is empty.
    pub fn set_account(&mut self, account: Option<String>) -> Result<(), DomainError> {
        self.account = match account {
            None => None,
            Some(value) => Some(take_account(&value)?),
        };
        Ok(())
    }
}

/// Explicit repo → slug override. Unlisted repos use a parsed remote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeRepoMap {
    repo: RepoId,
    slug: ForgeSlug,
}

impl ForgeRepoMap {
    /// Maps one repository to a forge slug.
    #[must_use]
    pub const fn new(repo: RepoId, slug: ForgeSlug) -> Self {
        Self { repo, slug }
    }

    /// Repository this override applies to.
    #[must_use]
    pub const fn repo(&self) -> RepoId {
        self.repo
    }

    /// Forge path for [`Self::repo`].
    #[must_use]
    pub fn slug(&self) -> &ForgeSlug {
        &self.slug
    }
}

/// Project forge settings. Defaults keep every option on once a connection exists.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ForgeSettings {
    connection: Option<ForgeConnection>,
    repos: Vec<ForgeRepoMap>,
    import_label: Option<String>,
    options: ForgeOptions,
}

impl ForgeSettings {
    /// Empty settings with all pull-request options enabled.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds settings after validating the label and unique repo overrides.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the label length is wrong or a repo is mapped twice.
    pub fn from_parts(
        connection: Option<ForgeConnection>,
        repos: Vec<ForgeRepoMap>,
        import_label: Option<&str>,
        options: ForgeOptions,
    ) -> Result<Self, DomainError> {
        let import_label = take_label(import_label)?;
        validate_maps(&repos)?;
        Ok(Self {
            connection,
            repos,
            import_label,
            options,
        })
    }

    /// Active connection, if any.
    #[must_use]
    pub fn connection(&self) -> Option<&ForgeConnection> {
        self.connection.as_ref()
    }

    /// Explicit slug overrides.
    #[must_use]
    pub fn repos(&self) -> &[ForgeRepoMap] {
        &self.repos
    }

    /// Issue-import label; `None` turns import off.
    #[must_use]
    pub fn import_label(&self) -> Option<&str> {
        self.import_label.as_deref()
    }

    /// The four behaviour switches.
    #[must_use]
    pub const fn options(&self) -> ForgeOptions {
        self.options
    }

    /// Whether approve opens a pull request for mapped repos.
    #[must_use]
    pub const fn pr_on_approve(&self) -> bool {
        self.options.get(ForgeOption::PrOnApprove)
    }

    /// Whether unresolved review threads become fix tasks.
    #[must_use]
    pub const fn comments_to_fix_tasks(&self) -> bool {
        self.options.get(ForgeOption::CommentsToFixTasks)
    }

    /// Whether merge waits for green CI.
    #[must_use]
    pub const fn require_ci_green(&self) -> bool {
        self.options.get(ForgeOption::RequireCiGreen)
    }

    /// Whether the agent branch is deleted on the forge after merge.
    #[must_use]
    pub const fn delete_branch_after_merge(&self) -> bool {
        self.options.get(ForgeOption::DeleteBranchAfterMerge)
    }
}

fn validate_api_base(api_base: &Url) -> Result<(), DomainError> {
    if api_base.scheme() != "https" {
        return Err(DomainError::Invalid {
            field: "api_base",
            reason: "must be https",
        });
    }
    if api_base.host_str().is_none() {
        return Err(DomainError::Invalid {
            field: "api_base",
            reason: "must include a host",
        });
    }
    Ok(())
}

fn take_account(value: &str) -> Result<String, DomainError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Invalid {
            field: "account",
            reason: "must not be empty",
        });
    }
    Ok(trimmed.to_owned())
}

fn take_label(label: Option<&str>) -> Result<Option<String>, DomainError> {
    let Some(label) = label else {
        return Ok(None);
    };
    let trimmed = label.trim();
    let len = trimmed.chars().count();
    if len == 0 || len > IMPORT_LABEL_MAX {
        return Err(DomainError::Invalid {
            field: "import_label",
            reason: "must be 1..=50 characters",
        });
    }
    Ok(Some(trimmed.to_owned()))
}

fn validate_maps(repos: &[ForgeRepoMap]) -> Result<(), DomainError> {
    for (index, map) in repos.iter().enumerate() {
        if repos[..index]
            .iter()
            .any(|earlier| earlier.repo == map.repo)
        {
            return Err(DomainError::Invalid {
                field: "repos",
                reason: "repo mappings must be unique",
            });
        }
    }
    Ok(())
}
