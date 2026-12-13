# Claude fixtures (sanitized)

Source: recorded ACP / headless sessions against `claude-agent-acp` + Claude Code.
Recorded 2026-12-12 against `claude-agent-acp` 0.117.1 + Claude Code (subscription login).

## Contents

| File | Kind | Notes |
|---|---|---|
| `basic.jsonl` | ACP | Prompt → streamed updates / end_turn |
| `tool-permission.jsonl` | ACP | Mode `default`; `session/request_permission` for Write |
| `cancel.jsonl` | ACP | `session/cancel` mid-turn |
| `load.jsonl` | ACP | `session/load` resume (connector resume still TBD) |
| `mcp.jsonl` / `terminal.jsonl` | ACP | MCP HTTP inject / shell tool (not ACP terminal) |
| `stream-*.jsonl` / `headless.jsonl` | Native stream-json / `-p` | Alternate transport; not mapped by ACP replay |
| `model-catalog.json` | ACP `session/new` models | Sanitized `configOptions` `id=model` options from `basic.jsonl` for catalog discovery tests |

`*.session-id` hold redacted session ids from the recording. Empty `*.stderr` are placeholders.

## Sanitization rules

Apply `tests/common/sanitize.rs` (via `cargo test -p as-providers --test sanitize_fixtures rewrite_fixtures -- --ignored`) before committing new recordings:

- Absolute home/project paths → `/home/user/...` (toy cwd → `/home/user/repo`)
- Encoded project path segments (`-Users-…`) → `-home-user-…`
- Emails → `user@example.com`; org/account labels → `Example Org` / `Claude Plan`
- MCP bearer tokens → `Bearer REDACTED`
- Messaging socket paths under `/tmp/cc-socks/` → `…/REDACTED`
- Bare OS usernames in tool output → `fixture`
- Session-id sidecar files rewritten to stable placeholder UUIDs
- `availableCommands` / stream `commands` / `slash_commands` / `skills` → short generic allowlisted list (`review`, `init`, `test`)
- Extra agent presets in `configOptions` (`id=agent`) → `Default` only
- Host plugin MCP inventories cleared; HTTP MCP server names allowlisted to `agent-space`

Do not re-copy raw session recordings without running the same scrub. CI must never call the live Claude CLI; replay tests only read these files.
