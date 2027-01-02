//! Transfer service values ↔ wire DTOs.

use kas_app::{DownloadInfo, DownloadSource, UploadState};
use kas_domain as domain;
use kas_protocol::{self as wire, ApiError, DownloadDto, ErrorCode, UploadDto};

/// Parses a wire upload id.
///
/// # Errors
/// [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_upload_id(id: &wire::UploadId) -> Result<domain::UploadId, ApiError> {
    id.as_str()
        .parse()
        .map_err(|_| bad_id("upload", id.as_str()))
}

/// Parses a wire download id.
///
/// # Errors
/// [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_download_id(id: &wire::DownloadId) -> Result<domain::DownloadId, ApiError> {
    id.as_str()
        .parse()
        .map_err(|_| bad_id("download", id.as_str()))
}

/// Wire download source → application source.
///
/// # Errors
/// [`ErrorCode::BadRequest`] when an id is not a UUID.
pub(crate) fn download_source(source: wire::DownloadSource) -> Result<DownloadSource, ApiError> {
    Ok(match source {
        wire::DownloadSource::Attachment { id } => {
            DownloadSource::Attachment(super::parse_attachment_id(&id)?)
        }
        wire::DownloadSource::ProjectPath { project, path } => DownloadSource::ProjectPath {
            project: super::parse_project_id(&project)?,
            path,
        },
        wire::DownloadSource::MoveFile { .. } => {
            return Err(ApiError {
                code: ErrorCode::BadRequest,
                message: "moving projects between devices is not available on this device yet"
                    .to_owned(),
            });
        }
    })
}

/// Upload state → DTO.
#[must_use]
pub(crate) fn upload(state: &UploadState) -> UploadDto {
    UploadDto {
        upload: wire::UploadId::new(state.upload.to_string()),
        received: state.received,
        chunk_bytes: state.chunk_bytes,
        attachment: state.attachment.as_ref().map(super::attachment),
    }
}

/// Download info → DTO.
#[must_use]
pub(crate) fn download(info: &DownloadInfo) -> DownloadDto {
    DownloadDto {
        download: wire::DownloadId::new(info.download.to_string()),
        name: info.name.clone(),
        size: info.size,
        sha256: info.sha256.clone(),
    }
}

fn bad_id(label: &str, raw: &str) -> ApiError {
    ApiError {
        code: ErrorCode::BadRequest,
        message: format!("invalid {label} id `{raw}`"),
    }
}
