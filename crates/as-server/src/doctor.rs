//! Doctor-check provider injected by the composition root.

use as_app::DoctorReport;
use futures_util::future::BoxFuture;
use std::sync::Arc;

/// Builds a structured doctor report without depending on as-daemon types.
pub type DoctorRunner = Arc<dyn Fn() -> BoxFuture<'static, DoctorReport> + Send + Sync>;
