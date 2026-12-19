//! Fakes for command ports: system monitor, runner, progress parsers.

mod monitor;
mod progress;
mod runner;

pub use monitor::FakeSystemMonitor;
pub use progress::{FakeProgressParser, FakeProgressParsers};
pub use runner::{FakeCommandRunner, FakeProcess, FakeProcessScript};
