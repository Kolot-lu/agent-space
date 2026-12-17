# Kolot Agent Space

<!-- markdownlint-disable MD033 -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/mark-white.svg">
  <img src=".github/assets/mark-black.svg" alt="Kolot Agent Space" width="64" height="64">
</picture>
<!-- markdownlint-enable MD033 -->

Local desktop app that runs and coordinates AI coding agents.

Kolot Agent Space (KAS) orchestrates the coding CLIs you already use and are logged
into (for example Claude Code and Cursor). A coordinator agent plans work
and delegates to worker agents that talk to each other through the app,
with full visibility and control over every session.

## Status

Early development — **not usable yet**. Nothing is installable from this
repository today.

Planned goals:

- Projects with their own folder, context, and set of agents
- A coordinator that plans tasks, starts workers, and can pause, resume,
  or stop them
- Support for installed agent CLIs (Claude Code, Cursor, and others via a
  provider registry)
- Cross-platform desktop builds (macOS, Windows, Linux) once the core is
  ready

## Architecture at a glance

A **Rust daemon** owns state and processes. A thin **native UI** (nsh / TSX)
talks to it over a local WebSocket API. Agents connect over **ACP** (Agent
Client Protocol); the daemon also exposes **MCP** tools for coordinators
and workers.

| Crate | Role |
| --- | --- |
| `kas-domain` | Pure domain model of Kolot Agent Space: identifiers, entities, state machines and domain events. |
| `kas-app` | Application layer: use cases and the ports (traits) that adapters implement. |
| `kas-protocol` | Data types of the UI API (requests, responses, events) shared with the client app. |
| `kas-store` | SQLite persistence: repository port implementations and schema migrations. |
| `kas-providers` | Agent providers: the ACP client, provider profiles and the headless fallback. |
| `kas-runtime` | Process supervision, process-tree control, git worktrees and system observation. |
| `kas-index` | Code map: symbol extraction and reference ranking for project memory. |
| `kas-embed` | Text embedders for semantic search: a local model by default, an optional HTTP API. |
| `kas-mcp` | MCP tool surface exposed to agents and external AI apps. |
| `kas-server` | HTTP server: the MCP endpoint and the WebSocket UI API. |
| `kas-remote` | Device identity, pairing and transports for controlling remote daemons. |
| `kas-daemon` | The `kas` binary: composition root and command-line interface. |

## Building from source

Requirements: [rustup](https://rustup.rs/) with the stable toolchain
(see `rust-toolchain.toml`).

```bash
cargo build
cargo xtask ci
```

`cargo xtask ci` runs the same checks as continuous integration: formatting,
Clippy, tests, documentation, unused and banned dependencies, and duplicate
code detection.

## Development

Requires Rust, [nsh](https://nsh.dev), and at least one provider CLI (Claude
Code or Cursor) logged in. From the repo root:

```bash
cargo xtask run
```

Builds `kas` and `fake-acp-agent`, then starts the desktop app (`--release` for
a release build). App data: macOS `~/Library/Application Support/lu.kolot.kas`,
Linux `~/.local/share/kas`, Windows `%APPDATA%\kolot\kas\data`. When the UI is
frozen, `kas panic --yes` stops all agent commands and pauses agents via the
running daemon (same as the Panic button).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for prerequisites, workflow, and
style. Please also read the [Code of Conduct](CODE_OF_CONDUCT.md).

## Security

To report a vulnerability, follow [SECURITY.md](SECURITY.md). Do not open
a public issue for security problems.

## License

Copyright 2026 Anton Kolot. Licensed under the
[Apache License 2.0](LICENSE); see also [NOTICE](NOTICE). Third-party
components are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

The name "Kolot Agent Space" and the logo are not covered by the license. Forks
are welcome under a different name and logo; see [TRADEMARKS.md](TRADEMARKS.md).
