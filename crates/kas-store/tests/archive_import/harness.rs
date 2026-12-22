//! Seeds a rich project, exports it, and imports archives back.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::support::{self, PROJECT, Seeded};
use kas_app::ports::SearchIndex;
use kas_app::ports::{
    ArchiveImport, IdGen, ProjectImportPlan, ProjectImported, RepoPlacement, WriteMode,
};
use kas_app::{
    ArchiveManifest, ArchiveOptions, ArchiveSource, FeedRepo, ProjectRepo, ReportRepo, ReviewRepo,
};
use kas_domain::{
    AgentId, FeedEntry, FeedEntryId, FeedKind, NewQuestion, NewReport, ProjectId, Question,
    QuestionId, Report, ReportId, ReportOutcome, ReviewId, TaskId, TaskReviewRecord,
};
use kas_store::{ArchiveReader, ArchiveRestorer};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::seed::seed_raw;

pub(crate) use crate::dump::{dump, raw, scalar, trim, uuids_in};

/// Ids for copies, far from the seeded ones.
pub(crate) struct CopyIds(Mutex<u128>);

impl CopyIds {
    /// One generator for the whole test binary, so copies never reuse an id.
    pub(crate) fn shared() -> Arc<Self> {
        static IDS: std::sync::OnceLock<Arc<CopyIds>> = std::sync::OnceLock::new();
        Arc::clone(IDS.get_or_init(|| Arc::new(Self(Mutex::new(50_000)))))
    }
}

impl IdGen for CopyIds {
    fn next_uuid(&self) -> Uuid {
        let mut next = self.0.lock().expect("ids");
        *next += 1;
        Uuid::from_u128(*next)
    }
}

pub(crate) fn project() -> ProjectId {
    ProjectId::from_uuid(Uuid::from_u128(PROJECT))
}

pub(crate) fn uid(n: u128) -> String {
    Uuid::from_u128(n).to_string()
}

pub(crate) fn db_path(seeded: &Seeded) -> PathBuf {
    seeded.dir.path().join("kas.db")
}

/// Adds rows of every entity the archive carries to the base seed.
pub(crate) async fn seed_rich(seeded: &Seeded) -> PathBuf {
    let store = &seeded.store;
    let at = OffsetDateTime::UNIX_EPOCH;
    let agent = AgentId::from_uuid(Uuid::from_u128(720));
    let task = TaskId::from_uuid(Uuid::from_u128(710));
    let report = Report::new(
        NewReport {
            project: project(),
            agent,
            task: Some(task),
            outcome: ReportOutcome::Completed,
            summary: "done".into(),
            files_changed: vec![],
            learnings: vec![],
            blockers: None,
        },
        ReportId::from_uuid(Uuid::from_u128(760)),
        at,
    )
    .expect("report");
    store.reports().save(&report).await.expect("report");
    let entry = FeedEntry::new(
        FeedEntryId::from_uuid(Uuid::from_u128(761)),
        project(),
        at,
        FeedKind::Status,
        None,
        "status",
    )
    .expect("feed");
    store.feed().append(&entry).await.expect("feed");
    let question = Question::new(
        QuestionId::from_uuid(Uuid::from_u128(762)),
        NewQuestion {
            project: project(),
            task: Some(task),
            asker: agent,
            text: "why?".into(),
            context: None,
            blocking: false,
        },
        at,
    )
    .expect("question");
    kas_app::QuestionRepo::save(&store.questions(), &question)
        .await
        .expect("question");
    let review = TaskReviewRecord::new(
        ReviewId::from_uuid(Uuid::from_u128(763)),
        project(),
        task,
        agent,
        at,
    );
    store.reviews().save(&review).await.expect("review");
    let skills = seed_raw(&db_path(seeded), seeded.dir.path());
    store
        .search_index()
        .store_vectors(
            project(),
            &model(),
            &[("sym:one".to_owned(), vec![1.0, 0.0, 0.5])],
        )
        .await
        .expect("vectors");
    skills
}

pub(crate) fn model() -> kas_app::ports::EmbedModel {
    kas_app::ports::EmbedModel {
        id: "test-model".into(),
        dim: 3,
    }
}

/// Exports the seeded project and unpacks the archive.
pub(crate) async fn export_unpacked(
    seeded: &Seeded,
    skills: Option<&Path>,
    options: ArchiveOptions,
) -> (ArchiveManifest, tempfile::TempDir) {
    let path = seeded.dir.path().join("out.agentspace");
    let _ = std::fs::remove_file(&path);
    let mut plan = support::plan(seeded, &path, options);
    plan.projects[0].skills_root = skills.map(Path::to_path_buf);
    let manifest = kas_app::ArchiveSink::write(&seeded.store.archive_writer(), &plan, &|_| {})
        .await
        .expect("write");
    let out = tempfile::tempdir().expect("out");
    support::unzip(&path, out.path());
    ArchiveReader::new()
        .verify(out.path(), &manifest)
        .await
        .expect("verify");
    (manifest, out)
}

/// A seeded rich project with its table dump and its unpacked archive.
pub(crate) struct Exported {
    pub(crate) seeded: Seeded,
    pub(crate) before: BTreeMap<String, Vec<Vec<String>>>,
    pub(crate) manifest: ArchiveManifest,
    pub(crate) out: tempfile::TempDir,
}

pub(crate) async fn exported(options: ArchiveOptions) -> Exported {
    let seeded = crate::support::seed().await;
    let skills = seed_rich(&seeded).await;
    let before = dump(&seeded, &uid(PROJECT));
    let (manifest, out) = export_unpacked(&seeded, Some(&skills), options).await;
    Exported {
        seeded,
        before,
        manifest,
        out,
    }
}

pub(crate) fn restorer(seeded: &Seeded) -> ArchiveRestorer {
    seeded.store.archive_importer(CopyIds::shared())
}

/// Where the `core` repo lives on the importing device.
pub(crate) fn work_repo(seeded: &Seeded) -> PathBuf {
    seeded.dir.path().join("work").join("core")
}

pub(crate) fn plan(seeded: &Seeded, mode: WriteMode, options: ArchiveOptions) -> ProjectImportPlan {
    ProjectImportPlan {
        mode,
        repos: vec![RepoPlacement {
            name: "core".into(),
            path: Some(work_repo(seeded)),
        }],
        options,
    }
}

pub(crate) async fn import(
    seeded: &Seeded,
    unpacked: &Path,
    manifest: &ArchiveManifest,
    mode: WriteMode,
) -> ProjectImported {
    restorer(seeded)
        .import_project(
            unpacked,
            &manifest.projects[0],
            &plan(seeded, mode, manifest.options),
        )
        .await
        .expect("import")
}

/// Removes the project's data the way remove-project does.
pub(crate) async fn wipe(seeded: &Seeded) {
    seeded
        .store
        .projects()
        .delete_data(project())
        .await
        .expect("wipe");
}
