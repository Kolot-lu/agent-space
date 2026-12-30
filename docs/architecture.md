# Architecture

A short map of how Kolot Agent Space is built, for people who want to work on it or understand it.

A **Rust daemon** owns state and processes. A thin **native UI** (nsh / TSX)
talks to it over a local WebSocket API. Agents connect over **ACP** (Agent
Client Protocol); the daemon also exposes **MCP** tools for coordinators
and workers. See the [MCP tool reference](mcp-tools.md).

| Crate | Role |
| --- | --- |
| `kas-domain` | Pure domain model of Kolot Agent Space: identifiers, entities, state machines and domain events. |
| `kas-app` | Application layer: use cases and the ports (traits) that adapters implement. |
| `kas-protocol` | Data types of the UI API (requests, responses, events) shared with the client app. |
| `kas-store` | SQLite persistence: repository port implementations and schema migrations. |
| `kas-providers` | Agent providers: the ACP client, provider profiles and the headless fallback. |
| `kas-runtime` | Process supervision, process-tree control, git worktrees and system observation. |
| `kas-forge` | GitHub and GitLab clients behind the forge port. |
| `kas-index` | Code map: symbol extraction and reference ranking for project memory. |
| `kas-embed` | Text embedders for semantic search: a local model. |
| `kas-mcp` | MCP tool surface exposed to agents and external AI apps. |
| `kas-server` | HTTP server: the MCP endpoint and the WebSocket UI API. |
| `kas-remote` | Device identity, pairing and transports for controlling remote daemons. |
| `kas-daemon` | The `kas` binary: composition root and command-line interface. |

## Where things are

- `crates/` holds the Rust workspace described above. Dependencies point inward: domain, then
  application, then adapters, then server, then daemon. See [CONTRIBUTING](../CONTRIBUTING.md).
- `app/` is the desktop app (React and TypeScript on [nsh](https://nsh.dev)). Its
  `app/src/generated` types are produced from `kas-protocol` by `cargo xtask gen-ts`.
- `xtask/` is the developer tool run as `cargo xtask`: CI steps, packaging, and the update tests.
- Agents talk to the daemon through MCP: see [the MCP tool reference](mcp-tools.md).
