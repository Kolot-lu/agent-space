//! Cargo build / check / clippy progress.

use super::ansi::strip_ansi;
use kas_app::ProgressParser;
use kas_domain::CommandProgress;

/// Counts `Compiling` / `Checking` lines as completed units.
#[derive(Debug, Default)]
pub(crate) struct CargoBuildParser {
    done: u32,
}

impl ProgressParser for CargoBuildParser {
    fn feed(&mut self, line: &str) -> Option<CommandProgress> {
        let line = strip_ansi(line);
        let line = line.trim_start();
        if is_unit_line(line) {
            self.done = self.done.saturating_add(1);
            return Some(CommandProgress::Build {
                done: self.done,
                total: None,
            });
        }
        None
    }
}

fn is_unit_line(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("Compiling ") || line.starts_with("Checking ")
}
