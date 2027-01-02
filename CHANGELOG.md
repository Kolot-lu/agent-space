# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- A device that cannot update itself says why: a development build, an install folder that
  does not accept new files, or updates switched off. The install command is shown only when
  it helps.

### Fixed

- Closing a task whose work reached main under new commit ids, after a rebase merge or a
  cherry-pick, says that all of its work is already in main instead of counting commits that
  "stay out of main".

## [0.1.1] - 2026-12-30

### Changed

- Providers has one page, in Settings. Its cards show every action (Update, Switch account,
  Sign out, Reinstall, Remove) directly, and the Providers item in the sidebar opens it. The
  "Failover settings" button, which led nowhere, is gone.
- The task board stays readable with many tasks: cards show one line of the report and the
  assignee with its state, filters by assignee and a search over titles join Phase, Role and
  Plan node and are remembered per project, and Done shows the last 20 tasks with "Show all".
- A task moves to In progress by itself when its agent starts working on it: a message about
  the task, the agent asking for its task, or a command it runs for the task.
- The Commands page shows who started each command (the agent's name and provider), the task
  it was working on, and one line on what the command is for. Clicking the agent or the task
  opens it.
- Feed shows the servers the coordinator started and its screenshots in a Preview block, and an
  agent's Preview switch shows how many of its servers are running.
- The coordinator asks every question that needs your answer, choice or approval through
  "Needs you", with a notification, instead of only in its reply.
- A coordinator that ends its reply with a question in plain text, instead of asking through
  the question system, still reaches "Needs you" with a notification, and Feed marks the reply
  "Waiting for your answer".

### Fixed

- Memory use is counted the way the system counts it. On macOS, cache the system hands back
  on demand no longer reads as used, so heavy commands do not wait on a healthy machine. The
  coordinator hears that commands wait for memory only when one really does, at most once per
  quarter hour.
- The app no longer shows stale agents, tasks or commands after a burst of activity: when it
  falls behind the daemon's events, it reads its data again, and streamed agent text is sent
  in short bursts instead of one event per word.
- Overlap warnings count only a task's own changes. A worker that starts from a branch with
  other tasks' work no longer sets off a warning for every pair of tasks, and the coordinator
  gets one message per check.
- A stopped command no longer stays under "Running" on the Commands page and in the sidebar.
  The app reads the command list again when the page opens, the window comes back or the
  computer wakes.
- The list of servers an agent started no longer fills up with the short-lived ports of test
  runs. Running servers come first, and only the last few stopped ones stay listed.
- The "Update available on <device>" strip now agrees with the device card. It has an Update
  button when the device can update, and says why when it cannot, with the command that
  installs a release. Opening Devices checks each device for updates again when the last
  check is older than six hours.
- Agents that read another agent's output see whole messages instead of one line per streamed
  word, and a session without token counts shows "unknown" instead of 0.

## [0.1.0] - 2026-12-30

### Added

#### Agents and providers

- Run Claude Code, Cursor Agent and opencode through the CLIs and accounts you already have.
- A coordinator plans the work and starts workers that message each other through the app.
- Find, install (Claude Code, Cursor Agent) and sign in to a CLI from the app; `kas doctor` checks it.
- KAS downloads the adapter it starts an installed Claude Code with: from the app, or with `kas provider install claude` on a server.
- Update says when the newest version is already installed. A provider card with a problem names
  the fix: reinstall a missing or broken CLI, install a KAS copy beside your own, or sign in again.

#### Tasks and review

- A task board where each task ends in a report that is approved or sent back.
- A git worktree per worker, a merge queue with checks, and GitHub or GitLab pull requests.
- An optional reviewer agent, checkpoints with rollback, and warnings about overlapping work.

#### Plan

- A project plan with phases and a mind map that follows the tasks.

#### Chat and questions

- Talk to any agent, attach files, queue messages and answer permission requests.
- Agent questions wait in "Needs you" and are answered in a dialog, with system notifications.

#### Memory and rules

- Project memory with search (optionally semantic) and a code map for agents.
- Project rules that agents propose and you approve, with import and export.
- Secrets handed to commands by name and masked in their output.

#### Commands and resources

- One queue for builds and tests, with limits, live output and a memory guard.
- Token usage, budgets and provider limits, with agents resuming when a limit resets.
- Disk usage and cleanup, a Panic button and `kas panic --yes`.

#### Remote devices

- Control a `kas` daemon on another machine over SSH, a VPN address or peer to peer.
- Full or view-only access, port forwarding and `kas service install` for a server.
- `kas devices` on a server lists the paired computers and revokes a lost one.

#### Install and updates

- A desktop app that includes the daemon, and install scripts for `kas` alone.
- `kas` for Linux starts on glibc 2.34 and newer (Ubuntu 22.04, Debian 12, RHEL 9).
- Updates from the app or `kas update`, with a database backup and rollback.
- Backups, and moving projects between machines with `kas export` and `kas import`.

### Known limits

- Intel Macs have no semantic search (ONNX Runtime has no build for them); keyword search works.
- Releases are not signed with an Apple or Windows certificate, so the system warns at first launch.
- Tested by hand only on macOS (Apple Silicon) and an Ubuntu 24.04 server; the other builds pass
  the automatic tests or are built by the release workflow, but nobody has tried them by hand yet.
- Codex CLI is listed as coming soon.
- Linux arm64 has the daemon only, and the Linux app needs GTK 4 and WebKitGTK 6.
- Notifications come from the running app: none after it is closed, and on macOS only from a packaged app.
- Peer to peer access is off until the daemon is started with `kas serve --iroh`
  (or `kas service install --iroh`); the daemon the app starts does not have it on.

[Unreleased]: https://github.com/Kolot-lu/agent-space/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/Kolot-lu/agent-space/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/Kolot-lu/agent-space/releases/tag/v0.1.0
