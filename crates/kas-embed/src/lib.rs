//! Text embedders for semantic search: a local model by default, an optional HTTP API.
//!
//! Provides embedder implementations: a local model by default and an optional HTTP embedding
//! API. Model download and ONNX runtime stay isolated here. Chunking, hybrid search ranking and
//! storage of vectors are not owned by this crate.

mod error;
mod http;
mod local;
mod lock;
mod model;
mod prefix;
mod switch;
#[cfg(feature = "testing")]
mod test_model;
mod vector;

pub use http::{HttpEmbedder, HttpEmbedderConfig};
pub use local::{
    LOCAL_MODEL_AVAILABLE, LocalDownloadProgress, LocalEmbedder, LocalEmbedderConfig, LocalModel,
};
pub use switch::SwitchableEmbedder;
