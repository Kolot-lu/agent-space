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
| `as-domain` | Pure domain model of Agent Space: identifiers, entities, state machines and domain events. |
| `as-app` | Application layer: use cases and the ports (traits) that adapters implement. |
| `as-protocol` | Data types of the UI API (requests, responses, events) shared with the client app. |
| `as-store` | SQLite persistence: repository port implementations and schema migrations. |
| `as-providers` | Agent providers: the ACP client, provider profiles and the headless fallback. |
| `as-runtime` | Process supervision, process-tree control, git worktrees and system observation. |
| `as-index` | Code map: symbol extraction and reference ranking for project memory. |
| `as-embed` | Text embedders for semantic search: a local model by default, an optional HTTP API. |
| `as-mcp` | MCP tool surface exposed to agents and external AI apps. |
| `as-server` | HTTP server: the MCP endpoint and the WebSocket UI API. |
| `as-remote` | Device identity, pairing and transports for controlling remote daemons. |
| `as-daemon` | The `agent-space` binary: composition root and command-line interface. |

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

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for prerequisites, workflow, and
style. Please also read the [Code of Conduct](CODE_OF_CONDUCT.md).

## Security

To report a vulnerability, follow [SECURITY.md](SECURITY.md). Do not open
a public issue for security problems.

## License

Copyright 2026 Anton Kolot. Licensed under the
[Apache License 2.0](LICENSE); see also [NOTICE](NOTICE).

The name "Kolot Agent Space" and the logo are not covered by the license. Forks
are welcome under a different name and logo; see [TRADEMARKS.md](TRADEMARKS.md).
