# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- Renamed the product to **Kolot Agent Space** (KAS): crates are `kas-*`, the daemon
  binary is `kas`, environment variables use the `KAS_` prefix (`KAS_UI_TOKEN`,
  `KAS_CLAUDE_ACP`, `KAS_CURSOR_AGENT`, `KAS_ALLOW_LIVE_PROVIDER_CHECK`, `KAS_BINARY`),
  and the MCP server name passed to agents is `kas`.
- Data directory identity is now `ProjectDirs::from("lu", "kolot", "kas")`. On first
  start the daemon moves an existing pre-rename data directory into the new location
  when the new path is empty.

### Added

- Initial project structure.
