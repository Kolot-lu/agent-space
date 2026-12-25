//! Project-wide secret redaction cache.
//!
//! A project that has secret values (stored or proposed) is redacted only against the open
//! vault: until it opens, writes that need its redactor wait (off the async workers) instead of
//! being stored or emitted unmasked. Projects without values never wait.
//!
//! Known gap: a value split across two streamed assistant chunks is not caught.
//! Agents do not normally see values, so this only matters after deliberate
//! exfiltration. An agent with a shell can still read a value it was given;
//! redaction is not a sandbox.

use crate::AppResult;
use crate::ports::{AgentRepo, ChangesetRepo, SecretRepo, SecretStore};
use kas_domain::{AgentId, ProjectId, Redactor, SecretId};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

/// Cached project redactors built from every stored secret value.
pub struct SecretRedaction {
    pub(super) secrets: Arc<dyn SecretRepo>,
    pub(super) store: Arc<dyn SecretStore>,
    agents: Arc<dyn AgentRepo>,
    pub(super) changesets: OnceLock<Arc<dyn ChangesetRepo>>,
    pub(super) opening: tokio::sync::OnceCell<()>,
    cache: RwLock<HashMap<ProjectId, Arc<Redactor>>>,
    stale: Mutex<HashSet<ProjectId>>,
    generation: Mutex<HashMap<ProjectId, u64>>,
    agent_projects: RwLock<HashMap<AgentId, ProjectId>>,
    pub(super) missing_logged: Mutex<HashSet<SecretId>>,
    builds: Mutex<u32>,
}

impl SecretRedaction {
    /// Builds a cache over secret metadata, the vault and agent lookup.
    #[must_use]
    pub fn new(
        secrets: Arc<dyn SecretRepo>,
        store: Arc<dyn SecretStore>,
        agents: Arc<dyn AgentRepo>,
    ) -> Arc<Self> {
        Arc::new(Self {
            secrets,
            store,
            agents,
            changesets: OnceLock::new(),
            opening: tokio::sync::OnceCell::new(),
            cache: RwLock::new(HashMap::new()),
            stale: Mutex::new(HashSet::new()),
            generation: Mutex::new(HashMap::new()),
            agent_projects: RwLock::new(HashMap::new()),
            missing_logged: Mutex::new(HashSet::new()),
            builds: Mutex::new(0),
        })
    }

    /// Also masks values that agents proposed and the user has not decided on yet.
    /// Only the first call binds.
    pub fn bind_changesets(&self, changesets: Arc<dyn ChangesetRepo>) {
        let _ = self.changesets.set(changesets);
    }

    /// How many times a project redactor was built. Tests use this for cache hits.
    #[must_use]
    pub fn build_count(&self) -> u32 {
        *crate::services::lock(&self.builds)
    }

    /// Marks `project` stale so the next use rebuilds its redactor.
    pub fn mark_stale(&self, project: ProjectId) {
        let mut generation = crate::services::lock(&self.generation);
        let next = generation
            .get(&project)
            .copied()
            .unwrap_or(0)
            .saturating_add(1);
        generation.insert(project, next);
        drop(generation);
        crate::services::lock(&self.stale).insert(project);
    }

    /// Rebuilds the project redactor when the cache is cold or stale.
    ///
    /// # Errors
    /// Returns storage failures from listing secret metadata.
    pub async fn ensure(&self, project: ProjectId) -> AppResult<Arc<Redactor>> {
        if !self.is_stale(project)
            && let Some(hit) = read_map(&self.cache).get(&project).cloned()
        {
            return Ok(hit);
        }
        let seen = self.generation_of(project);
        let built = Arc::new(self.build(project).await?);
        let mut builds = crate::services::lock(&self.builds);
        *builds = builds.saturating_add(1);
        drop(builds);
        // Held across the check and the cache write so a concurrent `mark_stale`
        // cannot slip in between and have its stale flag cleared.
        let generation = crate::services::lock(&self.generation);
        if generation.get(&project).copied().unwrap_or(0) == seen {
            write_map(&self.cache).insert(project, Arc::clone(&built));
            crate::services::lock(&self.stale).remove(&project);
        }
        drop(generation);
        Ok(built)
    }

    /// Project of `agent`, cached after the first lookup.
    ///
    /// # Errors
    /// Returns storage failures. A missing agent yields `Ok(None)`.
    pub async fn project_of(&self, agent: AgentId) -> AppResult<Option<ProjectId>> {
        if let Some(project) = read_map(&self.agent_projects).get(&agent).copied() {
            return Ok(Some(project));
        }
        let Some(row) = self.agents.get(agent).await? else {
            return Ok(None);
        };
        write_map(&self.agent_projects).insert(agent, row.project_id());
        Ok(Some(row.project_id()))
    }

    /// Count of vault values currently loaded for every project.
    ///
    /// # Errors
    /// Returns storage failures.
    pub async fn value_count(&self, projects: &[ProjectId]) -> AppResult<usize> {
        let mut count = 0;
        for project in projects {
            count += self.load_pairs(*project).await?.len();
        }
        Ok(count)
    }

    async fn build(&self, project: ProjectId) -> AppResult<Redactor> {
        let pairs = self.load_pairs(project).await?;
        Ok(Redactor::new(
            pairs.iter().map(|(name, value)| (name, value)),
        ))
    }

    fn is_stale(&self, project: ProjectId) -> bool {
        crate::services::lock(&self.stale).contains(&project)
    }

    fn generation_of(&self, project: ProjectId) -> u64 {
        crate::services::lock(&self.generation)
            .get(&project)
            .copied()
            .unwrap_or(0)
    }
}

/// Masks `text` with the project redactor when compose has bound one.
///
/// # Errors
/// Storage failures while building the redactor; the text is never returned unmasked then.
pub(crate) async fn mask_project_text(
    deps: &crate::Deps,
    project: ProjectId,
    text: String,
) -> AppResult<String> {
    let Some(redaction) = deps.redaction.get() else {
        return Ok(text);
    };
    let redactor = redaction.ensure(project).await?;
    Ok(mask_owned(&redactor, text))
}

/// Masks report text fields when a project redactor is bound.
///
/// # Errors
/// Storage failures while building the redactor.
pub(crate) async fn mask_report(
    deps: &crate::Deps,
    report: kas_domain::Report,
) -> AppResult<kas_domain::Report> {
    let Some(redaction) = deps.redaction.get() else {
        return Ok(report);
    };
    let redactor = redaction.ensure(report.project()).await?;
    Ok(report.map_text(|text| mask_owned(&redactor, text)))
}

/// Masks memory text fields when a project redactor is bound.
///
/// # Errors
/// Storage failures while building the redactor.
pub(crate) async fn mask_record(
    deps: &crate::Deps,
    record: kas_domain::MemoryRecord,
) -> AppResult<kas_domain::MemoryRecord> {
    let Some(redaction) = deps.redaction.get() else {
        return Ok(record);
    };
    let redactor = redaction.ensure(record.project()).await?;
    Ok(record.map_text(|text| mask_owned(&redactor, text)))
}

/// Applies `redactor` to `text`, allocating only when a value matched.
#[must_use]
pub(crate) fn mask_owned(redactor: &Redactor, text: String) -> String {
    match redactor.redact(&text) {
        std::borrow::Cow::Borrowed(_) => text,
        std::borrow::Cow::Owned(masked) => masked,
    }
}

fn read_map<K, V>(lock: &RwLock<HashMap<K, V>>) -> std::sync::RwLockReadGuard<'_, HashMap<K, V>> {
    match lock.read() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn write_map<K, V>(lock: &RwLock<HashMap<K, V>>) -> std::sync::RwLockWriteGuard<'_, HashMap<K, V>> {
    match lock.write() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}
