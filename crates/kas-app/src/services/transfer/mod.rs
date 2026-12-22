//! Chunked, resumable file transfer between a client and the daemon's project store.

mod download;
mod service;
mod sweep;
mod upload;

pub use download::{DownloadChunk, DownloadInfo, DownloadSource};
pub use service::{CHUNK_BYTES, TransferService, UPLOAD_MAX_BYTES};
pub use upload::UploadState;
