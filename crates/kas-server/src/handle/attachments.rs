//! Attachment upload, metadata and image preview command handlers.

use super::{Handler, failure};
use crate::mapping;
use kas_app::AppError;
use kas_protocol::{CommandOutput, Outcome};
use std::path::PathBuf;

impl Handler {
    pub(super) async fn add_attachment(
        &self,
        project: kas_protocol::ProjectId,
        name: String,
        mime: Option<String>,
        data_base64: kas_protocol::SensitiveString,
    ) -> Outcome {
        self.with_project_id(project, |id| async move {
            let bytes = match mapping::decode_base64(data_base64.as_str()) {
                Ok(bytes) => bytes,
                Err(err) => return failure(err),
            };
            match self.attachments.add_bytes(id, name, mime, bytes).await {
                Ok(attachment) => attachment_ok(&attachment),
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn add_attachment_from_path(
        &self,
        project: kas_protocol::ProjectId,
        path: String,
    ) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.attachments.add_path(id, PathBuf::from(path)).await {
                Ok(attachment) => attachment_ok(&attachment),
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn get_attachments(&self, ids: Vec<kas_protocol::AttachmentId>) -> Outcome {
        let mut attachments = Vec::new();
        for id in ids {
            let parsed = match parse_one(&id) {
                Ok(parsed) => parsed,
                Err(error) => return Outcome::Failure { error },
            };
            match self
                .attachments
                .get(kas_app::ProjectScope::Owner, parsed)
                .await
            {
                Ok(attachment) => attachments.push(mapping::attachment(&attachment)),
                Err(AppError::NotFound { .. }) => {}
                Err(err) => return failure(err),
            }
        }
        Outcome::Success {
            output: CommandOutput::Attachments { attachments },
        }
    }

    pub(super) async fn get_attachment_content(&self, id: kas_protocol::AttachmentId) -> Outcome {
        let parsed = match parse_one(&id) {
            Ok(parsed) => parsed,
            Err(error) => return Outcome::Failure { error },
        };
        super::mapped(
            self.attachments
                .image_content(kas_app::ProjectScope::Owner, parsed)
                .await,
            |(attachment, bytes)| CommandOutput::AttachmentContent {
                mime: attachment.mime().to_owned(),
                data_base64: mapping::encode_base64(&bytes),
            },
        )
    }
}

fn parse_one(
    id: &kas_protocol::AttachmentId,
) -> Result<kas_domain::AttachmentId, kas_protocol::ApiError> {
    mapping::parse_attachment_id(id)
}

fn attachment_ok(attachment: &kas_domain::Attachment) -> Outcome {
    Outcome::Success {
        output: CommandOutput::Attachment {
            attachment: mapping::attachment(attachment),
        },
    }
}
