//! `TransferService` on in-memory fakes: chunked upload, resume and download.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "transfer/download.rs"]
mod download;
#[path = "transfer/finish.rs"]
mod finish;
#[path = "transfer/support.rs"]
mod support;
#[path = "transfer/upload.rs"]
mod upload;
