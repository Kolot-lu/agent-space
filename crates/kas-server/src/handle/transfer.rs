//! Chunked upload and download command handlers.

use super::{Handler, failure, mapped};
use crate::mapping;
use kas_protocol::{CommandOutput, Outcome, SensitiveString};

impl Handler {
    pub(super) async fn begin_upload(
        &self,
        project: kas_protocol::ProjectId,
        name: String,
        mime: Option<String>,
        size: u64,
        sha256: String,
    ) -> Outcome {
        self.with_project_id(project, |id| async move {
            mapped(
                self.transfer
                    .begin_upload(id, name, mime, size, sha256)
                    .await,
                |state| CommandOutput::Upload {
                    upload: mapping::upload(&state),
                },
            )
        })
        .await
    }

    pub(super) async fn upload_chunk(
        &self,
        upload: kas_protocol::UploadId,
        offset: u64,
        data: SensitiveString,
    ) -> Outcome {
        let id = match mapping::parse_upload_id(&upload) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        let bytes = match mapping::decode_base64(data.as_str()) {
            Ok(bytes) => bytes,
            Err(err) => return failure(err),
        };
        mapped(
            self.transfer.upload_chunk(id, offset, bytes).await,
            |state| CommandOutput::Upload {
                upload: mapping::upload(&state),
            },
        )
    }

    pub(super) async fn finish_upload(&self, upload: kas_protocol::UploadId) -> Outcome {
        let id = match mapping::parse_upload_id(&upload) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        mapped(self.transfer.finish_upload(id).await, |attachment| {
            CommandOutput::Attachment {
                attachment: mapping::attachment(&attachment),
            }
        })
    }

    pub(super) async fn cancel_upload(&self, upload: kas_protocol::UploadId) -> Outcome {
        let id = match mapping::parse_upload_id(&upload) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        mapped(self.transfer.cancel_upload(id).await, |()| {
            CommandOutput::Done
        })
    }

    pub(super) async fn begin_download(&self, source: kas_protocol::DownloadSource) -> Outcome {
        let source = match mapping::download_source(source) {
            Ok(source) => source,
            Err(error) => return Outcome::Failure { error },
        };
        mapped(self.transfer.begin_download(source).await, |info| {
            CommandOutput::Download {
                download: mapping::download(&info),
            }
        })
    }

    pub(super) async fn download_chunk(
        &self,
        download: kas_protocol::DownloadId,
        offset: u64,
    ) -> Outcome {
        let id = match mapping::parse_download_id(&download) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        mapped(self.transfer.download_chunk(id, offset).await, |chunk| {
            CommandOutput::DownloadChunk {
                data: mapping::encode_base64(&chunk.data),
                eof: chunk.eof,
            }
        })
    }

    pub(super) async fn finish_download(&self, download: kas_protocol::DownloadId) -> Outcome {
        let id = match mapping::parse_download_id(&download) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        mapped(self.transfer.finish_download(id).await, |()| {
            CommandOutput::Done
        })
    }
}
