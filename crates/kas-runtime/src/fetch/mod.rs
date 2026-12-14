//! HTTP download, verify and unpack for app-managed provider installs.

mod http;
mod unpack;

pub use http::HttpArtifactFetcher;
