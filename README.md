# Kolot Agent Space

<!-- markdownlint-disable MD033 -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/mark-white.svg">
  <img src=".github/assets/mark-black.svg" alt="Kolot Agent Space" width="64" height="64">
</picture>
<!-- markdownlint-enable MD033 -->

[![Latest release](https://img.shields.io/github/v/release/Kolot-lu/agent-space)](https://github.com/Kolot-lu/agent-space/releases/latest)
[![CI](https://github.com/Kolot-lu/agent-space/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Kolot-lu/agent-space/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/github/license/Kolot-lu/agent-space)](LICENSE)
![macOS | Windows | Linux](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-informational)

Local desktop app that runs and coordinates AI coding agents.
**[Download the latest release](https://github.com/Kolot-lu/agent-space/releases/latest)** ·
[Getting started](docs/getting-started.md) · [Install](#install) ·
[Quick start](#quick-start) · [Docs](docs/README.md) · [Changelog](CHANGELOG.md)

Kolot Agent Space (KAS) orchestrates the coding CLIs you already use and are logged
into (for example Claude Code and Cursor). A coordinator agent plans work
and delegates to worker agents that talk to each other through the app,
with full visibility and control over every session.

<!-- markdownlint-disable MD033 -->
<picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/readme/feed-dark.png"><img src=".github/assets/readme/feed-light.png" alt="The project feed: reports from the workers and a question that needs you" width="100%"></picture>
<!-- markdownlint-enable MD033 -->

- **Projects** with their own folders, context and set of agents.
- **A coordinator** that plans tasks, starts workers, and can pause, resume or stop them.
- **A task board and review flow:** every task ends in a report that you or the
  coordinator approve or send back.
- **Your own subscriptions:** agents run through the CLIs installed on your machine; KAS
  does not proxy or resell model access.
- **Everything stays local:** a daemon on your computer owns state and processes.

<!-- markdownlint-disable MD033 -->
<table>
<tr>
<td width="50%" valign="top"><p><b>Plan</b></p><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/readme/plan-dark.png"><img src=".github/assets/readme/plan-light.png" alt="The plan by phases, with where the project is now" width="100%"></picture></td>
<td width="50%" valign="top"><p><b>Task board and review</b></p><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/readme/tasks-dark.png"><img src=".github/assets/readme/tasks-light.png" alt="A task in review, with its changed files" width="100%"></picture></td>
</tr>
<tr>
<td width="50%" valign="top"><p><b>Agents and their commands</b></p><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/readme/agents-dark.png"><img src=".github/assets/readme/agents-light.png" alt="Four agents and the commands they run" width="100%"></picture></td>
<td width="50%" valign="top"><p><b>Questions for you</b></p><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/readme/question-dark.png"><img src=".github/assets/readme/question-light.png" alt="A question from an agent, with answers to choose from" width="100%"></picture></td>
</tr>
</table>
<!-- markdownlint-enable MD033 -->

## Requirements

| | Desktop app | `kas` daemon |
| --- | --- | --- |
| macOS | Apple Silicon (arm64) and Intel (x86_64) | arm64 and x86_64 |
| Windows | x64 | x64 |
| Linux | x86_64, Ubuntu 24.04 or newer | x86_64 and arm64, glibc 2.34 or newer |

The oldest supported Linux systems for `kas` are Ubuntu 22.04, Debian 12 and RHEL 9.
Alpine and other musl systems are not supported.

Known limit: on Intel Macs there is no semantic search (ONNX Runtime has no build for
them); keyword search works.

Tested by hand for 0.1.0: the desktop app on macOS (Apple Silicon) and `kas` on an
Ubuntu 24.04 x86_64 server. The automatic tests run on every change on macOS (Apple
Silicon), Windows and Linux x86_64. The Windows builds, the Linux desktop app, the Intel
Mac app and `kas` on Linux arm64 are built by the release workflow, but nobody has tried
them by hand yet. Reports are welcome in
[issues](https://github.com/Kolot-lu/agent-space/issues).

- **git** on your `PATH`; in a git repository with a commit, KAS gives every worker its
  own git worktree.
- **At least one agent CLI**, installed and signed in: Claude Code or Cursor Agent
  (opencode is supported too). The app can detect an existing install, download a
  supported CLI for you and guide the sign-in; `kas doctor` prints what it finds.
  Claude Code also needs the `claude-agent-acp` adapter; KAS downloads it for you (in the
  app, or with `kas provider install claude`). One on your `PATH` is used instead.
  Cursor cannot ask before each edit, so a Cursor agent set to "Ask me" only reads.
- Linux: the desktop app needs the GTK 4 and WebKitGTK 6 runtime libraries.

Releases are stable-only: pre-releases are not published and the updater never offers
them.

## Install

**App only:** the desktop app package includes the `kas` daemon, so downloading the app
(section 2) is enough. The app starts `kas` itself. It looks for it in this order: the
path in `KAS_BINARY`, `kas` on your `PATH`, the default install folder (`~/.local/bin`
on macOS and Linux; `%LOCALAPPDATA%\kas\bin` on Windows via `PATH`, see below), and
last the copy inside the app. A `kas` you installed yourself therefore always wins. The
copy inside the app updates together with the app; the daemon does not update it on its
own. On macOS the first open needs your approval (see "The app is not signed yet").

Install the standalone daemon (section 1) when you want the command line, a background
service, or a daemon that updates itself.
For a server or VPS you need only section 1: follow
[Run on a server or VPS](docs/server.md).

### 1. Install the daemon (`kas`)

The install scripts are files of every release. macOS and Linux:

```bash
curl -fsSL https://github.com/Kolot-lu/agent-space/releases/latest/download/install.sh | sh
```

This downloads the archive for your system from the
[latest release](https://github.com/Kolot-lu/agent-space/releases/latest), verifies it
against `SHA256SUMS` and installs `kas` into `~/.local/bin`. Set `KAS_INSTALL_DIR` to
use another folder and `KAS_VERSION` to pin a version. An app started from the Finder
or Dock finds `kas` in the default folder even when it is not on your shell `PATH`; in
a terminal, add the folder to `PATH` (the script prints the line).

Windows (PowerShell):

```powershell
irm https://github.com/Kolot-lu/agent-space/releases/latest/download/install.ps1 | iex
```

This installs `kas.exe` into `%LOCALAPPDATA%\kas\bin` and adds that folder to your
user `PATH`. **Restart the app** (and any open terminal) afterwards so it sees the new
`PATH`.

Check it with `kas --version` and `kas doctor`.

### 2. Install the desktop app

Download the package for your system from the
[latest release](https://github.com/Kolot-lu/agent-space/releases/latest):

| System | File |
| --- | --- |
| macOS, Apple Silicon | `kas-app-<version>-macos-aarch64.tar.gz` |
| macOS, Intel | `kas-app-<version>-macos-x86_64.tar.gz` |
| Windows, x64 | `kas-app-<version>-windows-x86_64.zip` |
| Linux, x86_64 | `kas-app-<version>-linux-x86_64.tar.gz` |

Unpack it and move the app to where you keep applications (on macOS, `/Applications`).
Optionally check the download against `SHA256SUMS` from the same release.

### The app is not signed yet

Releases are not signed with an Apple or Windows certificate, so the operating system
warns before the first launch. The files are built by the public release workflow and
listed in `SHA256SUMS`.

**macOS (Gatekeeper).** Pick one:

- Open it once, then go to **System Settings → Privacy & Security** and click
  **Open Anyway** next to the message about the app.
- On macOS 14 you can also right-click (or Control-click) the app and choose **Open**,
  then **Open** again.
- Or remove the quarantine flag in a terminal:
  `xattr -dr com.apple.quarantine "/Applications/Kolot Agent Space.app"`

**Windows (SmartScreen).** In the "Windows protected your PC" dialog click
**More info**, then **Run anyway**.

### macOS asks for access to folders

The agent CLIs (Claude Code, Cursor Agent and others) and the MCP servers in your own
configuration run as children of the app, so macOS shows their requests under the app's
name. In the first minutes you may see prompts such as "Kolot Agent Space would like to
access files in your Documents folder" or "on a network volume". The app does not need
them. Allow only the folders your projects live in. Denying a prompt is safe; at worst an
agent cannot read that folder. You can change your answers later in
**System Settings → Privacy & Security → Files and Folders**.

## Run on a server or VPS (no desktop app)

The daemon and the agents can run on a Linux server and keep working when your computer is
off; you control them from the desktop app. The steps (install, sign in to an agent CLI,
start the service, pair a computer, security) are in
[Run on a server or VPS](docs/server.md).

Without the desktop app the command line can install and run the daemon, pair and revoke
computers, check the setup (`kas doctor`), stop all agents (`kas panic`), and back up or
move data. It cannot create a new project, give agents tasks, or answer their questions:
for that you need the app.

## Quick start

New to this? [Getting started](docs/getting-started.md) explains each step in plain words.

1. Open **Kolot Agent Space**. On first start it launches the daemon.
2. Open the provider setup and make sure at least one provider shows **Ready**. A card
   offers the next step: install the CLI, sign in, or use the copy it found.
3. **Add a project:** pick the folder your agents should work in (a git repository gives
   each worker its own worktree).
4. **Start a coordinator** in the project and choose its provider and model.
5. **Give it a task** in the feed, for example "add search to the product list". The
   coordinator plans, starts workers, and reports back; review each result on the task
   board and approve it or send it back with a comment.

If you need to stop everything at once, use the Panic button in the app or run
`kas panic --yes`.

### If the app says the daemon was not found

Only a build of the app that does not carry the daemon (for example one you built from
source) shows this. The app shows a card with the install command for your system. Run it, then press
**Retry** (on Windows, restart the app instead). To use a binary in another place, set
`KAS_BINARY` to its full path when you start the app. If `kas` is installed but the
app still cannot reach it, run `kas doctor` in a terminal.

## Updates

- **In the app:** a banner offers a new version. By default it installs when no agent
  is busy, or when you click **Update now**; in Settings you can turn the check off or
  install only on request. The database is backed up before each install, and a failed
  update rolls back by itself.
- **From a terminal:** `kas update` checks for a newer release and installs it
  (`kas update --check` only reports; `--yes` skips the prompt).
- The app and the daemon are released together under one version, and each updates
  itself. Update checks need network access to GitHub.

## Command line

`kas --help` lists everything. The ones you will use most:

| Command | What it does |
| --- | --- |
| `kas doctor` | Provider and git health checks. |
| `kas provider install claude` | Download the adapter for an installed Claude Code. |
| `kas update` | Check for a newer release and install it. |
| `kas panic --yes` | Stop all agent commands and pause every agent. |
| `kas backup` | List or restore database backups (works offline). |
| `kas export` / `kas import` | Move projects through a `.agentspace` file. |
| `kas service install` | Run the daemon as a service at boot or login (for a server or VPS). |
| `kas pair` / `kas connect` | Control a daemon on another machine from this one. |
| `kas devices` / `kas devices revoke` | List the computers paired with this daemon, or revoke one. |
| `kas exec` | Run a program with agent secrets resolved and output masked. |

App data lives in macOS `~/Library/Application Support/lu.kolot.kas`, Linux
`~/.local/share/kas`, Windows `%APPDATA%\kolot\kas\data`.

## Architecture at a glance

A **Rust daemon** owns state and processes. A thin **native UI** (nsh / TSX) talks to it
over a local WebSocket API. Agents connect over **ACP** (Agent Client Protocol); the daemon
also exposes **MCP** tools for coordinators and workers. The crate-by-crate overview is in
[Architecture](docs/architecture.md), the tools in the [MCP tool reference](docs/mcp-tools.md).

## Building from source

Requirements: [rustup](https://rustup.rs/) with the stable toolchain. `cargo build` builds
the workspace and `cargo xtask ci` runs the checks CI runs. Running the app from source,
the isolated development instance and the data folders are in
[Building and running from source](docs/development.md).

## Documentation

- [Getting started](docs/getting-started.md): a plain-language guide for new users.
- [Run on a server or VPS](docs/server.md)
- [Architecture](docs/architecture.md) and the [MCP tool reference](docs/mcp-tools.md)
- [Building and running from source](docs/development.md)
- [All documents](docs/README.md)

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
