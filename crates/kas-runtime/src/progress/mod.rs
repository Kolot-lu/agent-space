//! Incremental progress parsers for test runners and cargo builds.

mod ansi;
mod cargo_build;
mod cargo_test;
mod go_test;
mod jest;
mod nextest;
mod playwright;
mod pytest;
mod select;
mod tests_state;
mod vitest;

use cargo_build::CargoBuildParser;
use cargo_test::CargoTestParser;
use go_test::GoTestParser;
use jest::JestParser;
use kas_app::{ProgressParser, ProgressParsers};
use nextest::NextestParser;
use playwright::PlaywrightParser;
use pytest::PytestParser;
use select::{ParserKind, parser_kind};
use vitest::VitestParser;

/// Registry that picks a runner-specific [`ProgressParser`] from argv.
#[derive(Debug, Default, Clone, Copy)]
pub struct RunnerProgressParsers;

impl RunnerProgressParsers {
    /// Creates the registry.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl ProgressParsers for RunnerProgressParsers {
    fn for_argv(&self, argv: &[String]) -> Option<Box<dyn ProgressParser>> {
        let kind = parser_kind(argv)?;
        Some(box_parser(kind))
    }
}

fn box_parser(kind: ParserKind) -> Box<dyn ProgressParser> {
    match kind {
        ParserKind::CargoTest => Box::new(CargoTestParser::default()),
        ParserKind::Nextest => Box::new(NextestParser::default()),
        ParserKind::Jest => Box::new(JestParser::default()),
        ParserKind::Vitest => Box::new(VitestParser::default()),
        ParserKind::Playwright => Box::new(PlaywrightParser::default()),
        ParserKind::Pytest => Box::new(PytestParser::default()),
        ParserKind::GoTest => Box::new(GoTestParser::default()),
        ParserKind::CargoBuild => Box::new(CargoBuildParser::default()),
    }
}
