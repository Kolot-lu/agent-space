//! Doctor-check provider injected by the composition root.

use futures_util::future::BoxFuture;
use kas_app::DoctorReport;
use std::sync::Arc;

/// Builds a structured doctor report without depending on kas-daemon types.
pub type DoctorRunner = Arc<dyn Fn() -> BoxFuture<'static, DoctorReport> + Send + Sync>;
