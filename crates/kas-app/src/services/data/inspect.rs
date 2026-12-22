//! Dry run: read an archive and report what an import would meet. Writes nothing.

use super::DataService;
use super::types::{ArchivePreview, FormatUpgrade, ProjectPreview, RepoPreview};
use super::upgrade::ENTITY_VERSION;
use crate::ports::{ManifestProject, ProjectScan};
use crate::{AppError, AppResult};
use kas_domain::Project;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

impl DataService {
    /// Unpacks `path` into a private temp dir, verifies every checksum and builds
    /// the preview. The temp dir is removed before returning.
    ///
    /// # Errors
    /// [`AppError::Validation`] for refused archives, checksum mismatches (naming
    /// the file) and files from a newer app; store or I/O failures.
    pub async fn inspect_archive(&self, path: &Path) -> AppResult<ArchivePreview> {
        let deps = self.archive_deps()?;
        let unpacked = deps.unpacker.unpack(path).await?;
        let manifest = deps.source.read_manifest(unpacked.dir()).await?;
        deps.source.verify(unpacked.dir(), &manifest).await?;
        let local = self.projects.list().await?;
        let mut projects = Vec::with_capacity(manifest.projects.len());
        for entry in &manifest.projects {
            let scan = deps.source.scan_project(unpacked.dir(), entry).await?;
            let secrets = self.local_secret_names(&local, entry).await?;
            projects.push(preview_project(entry, &scan, &local, &secrets)?);
        }
        Ok(ArchivePreview {
            format_version: manifest.format_version,
            app_version: manifest.app_version,
            exported_at: manifest.exported_at,
            source: manifest.source,
            options: manifest.options,
            projects,
        })
    }

    async fn local_secret_names(
        &self,
        local: &[Project],
        entry: &ManifestProject,
    ) -> AppResult<BTreeSet<String>> {
        let same = local
            .iter()
            .find(|project| project.id().to_string() == entry.id)
            .or_else(|| {
                local
                    .iter()
                    .find(|project| project.name().as_str() == entry.name)
            });
        let Some(project) = same else {
            return Ok(BTreeSet::new());
        };
        let secrets = self
            .archive_deps()?
            .secrets
            .list_by_project(project.id())
            .await?;
        Ok(secrets
            .iter()
            .map(|secret| secret.name().as_str().to_owned())
            .collect())
    }
}

fn preview_project(
    entry: &ManifestProject,
    scan: &ProjectScan,
    local: &[Project],
    local_secrets: &BTreeSet<String>,
) -> AppResult<ProjectPreview> {
    Ok(ProjectPreview {
        id: entry.id.clone(),
        name: entry.name.clone(),
        counts: entry
            .entities
            .iter()
            .map(|(file, entity)| (file.clone(), entity.rows))
            .collect(),
        id_conflict: local
            .iter()
            .any(|project| project.id().to_string() == entry.id),
        name_conflict: local.iter().any(|project| {
            project.name().as_str() == entry.name && project.id().to_string() != entry.id
        }),
        repos: repo_previews(&scan.project, local),
        secrets_referenced: scan.secret_refs.iter().cloned().collect(),
        secrets_missing: scan
            .secret_refs
            .iter()
            .filter(|name| !local_secrets.contains(*name))
            .cloned()
            .collect(),
        upgrades: upgrades_needed(scan)?,
    })
}

fn upgrades_needed(scan: &ProjectScan) -> AppResult<Vec<FormatUpgrade>> {
    let mut out = Vec::new();
    for (file, version) in &scan.versions {
        if *version > ENTITY_VERSION {
            return Err(AppError::Validation(format!(
                "{file} was written by a newer app (version {version})"
            )));
        }
        if *version < ENTITY_VERSION {
            out.push(FormatUpgrade {
                file: file.clone(),
                from: *version,
                to: ENTITY_VERSION,
            });
        }
    }
    Ok(out)
}

fn repo_previews(project: &Value, local: &[Project]) -> Vec<RepoPreview> {
    let known_remotes: BTreeSet<&str> = local
        .iter()
        .flat_map(Project::repos)
        .filter_map(|repo| repo.remote())
        .collect();
    let Some(repos) = project.get("repos").and_then(Value::as_array) else {
        return Vec::new();
    };
    repos
        .iter()
        .map(|repo| {
            let text = |key: &str| repo.get(key).and_then(Value::as_str).map(str::to_owned);
            let remote = text("remote");
            let original_path = text("original_path").unwrap_or_default();
            let present = remote
                .as_deref()
                .is_some_and(|url| known_remotes.contains(url))
                || (!original_path.is_empty() && Path::new(&original_path).exists());
            RepoPreview {
                name: text("name").unwrap_or_default(),
                remote,
                original_path,
                missing: !present,
            }
        })
        .collect()
}
