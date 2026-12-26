//! Harness for transfer service tests.

#![allow(clippy::expect_used, clippy::unwrap_used, dead_code)]

use kas_app::testing::{
    FakeTransferFiles, FixedClock, InMemoryUploadRepo, RecordingEventBus, RejectingConnector,
    RejectingWorkspace, memory_deps, monogram_new_project, write_bare_git_dir,
};
use kas_app::{AppError, AttachmentService, Deps, ProjectService, TransferService, UploadRepo};
use std::sync::Arc;
use time::OffsetDateTime;

pub(crate) const HELLO: &[u8] = b"hello world";
pub(crate) const HELLO_SHA: &str =
    "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9";

pub(crate) struct Fx {
    pub(crate) deps: Deps,
    pub(crate) files: Arc<FakeTransferFiles>,
    pub(crate) uploads: Arc<InMemoryUploadRepo>,
    pub(crate) clock: Arc<FixedClock>,
    pub(crate) service: TransferService,
    pub(crate) project: kas_domain::Project,
    pub(crate) _git: tempfile::TempDir,
}

pub(crate) async fn fixture() -> Fx {
    let mut deps = memory_deps(
        Arc::new(RecordingEventBus::new()),
        Arc::new(RejectingConnector),
        Arc::new(RejectingWorkspace),
    );
    let clock = Arc::new(FixedClock::new(OffsetDateTime::UNIX_EPOCH));
    deps.clock = Arc::clone(&clock) as Arc<dyn kas_app::Clock>;
    let git = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(git.path(), "main");
    let project = ProjectService::new(deps.clone())
        .create(monogram_new_project("Demo", git.path().to_path_buf()))
        .await
        .unwrap();
    let files = Arc::new(FakeTransferFiles::new());
    let uploads = Arc::new(InMemoryUploadRepo::new());
    let service = TransferService::new(
        deps.clone(),
        Arc::clone(&files) as Arc<dyn kas_app::TransferFiles>,
        Arc::clone(&uploads) as Arc<dyn UploadRepo>,
    );
    Fx {
        deps,
        files,
        uploads,
        clock,
        service,
        project,
        _git: git,
    }
}

impl Fx {
    /// Begins the standard 11-byte `hello.txt` upload.
    pub(crate) async fn begin_hello(&self) -> kas_app::UploadState {
        self.service
            .begin_upload(
                self.project.id(),
                "hello.txt".into(),
                None,
                11,
                HELLO_SHA.into(),
            )
            .await
            .unwrap()
    }

    /// Begins the hello upload and sends its first five bytes.
    pub(crate) async fn begin_hello_partial(&self) -> kas_app::UploadState {
        let begun = self.begin_hello().await;
        self.service
            .upload_chunk(begun.upload, 0, HELLO[..5].to_vec())
            .await
            .unwrap();
        begun
    }

    /// Uploads the whole hello file in one chunk and finishes it.
    pub(crate) async fn upload_hello(&self) -> kas_domain::Attachment {
        let begun = self.begin_hello().await;
        self.service
            .upload_chunk(begun.upload, 0, HELLO.to_vec())
            .await
            .unwrap();
        self.service.finish_upload(begun.upload).await.unwrap()
    }

    pub(crate) fn attachments(&self) -> AttachmentService {
        AttachmentService::new(self.deps.clone())
    }
}

pub(crate) fn is_validation(err: &AppError, needle: &str) -> bool {
    matches!(err, AppError::Validation(message) if message.contains(needle))
}
