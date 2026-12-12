# Cursor fixtures (sanitized)

Source: workspace spike S2 (`spikes/fixtures/cursor/`, see `docs/spikes/S2-acp.md`).
Recorded 2026-12-12 against `cursor-agent` (ACP + headless `-p`).

## Contents

| File | Kind | Notes |
|---|---|---|
| `headless.jsonl` | Native stream-json / `-p` | `cursor-agent -p --trust --output-format stream-json`; mapped by headless NDJSON parser |
| `model-catalog.json` | ACP `session/new` models | Sanitized `models.availableModels` from S2 `basic.jsonl` for catalog discovery tests |

ACP session JSONL recordings stay in the workspace spike until a later replay task needs them in-tree.

## Sanitization rules

Before these files entered the git tree:

- Absolute home/project paths → `/home/user/...`
- Usernames / emails / account labels stripped or replaced with placeholders
- Session / request ids rewritten to stable placeholder UUIDs
- Assistant / thinking text rewritten to generic fixture content (no host MCP banners)

Do not re-copy raw spike fixtures without the same scrub. CI must never call the live `cursor-agent`; parse tests only read these files.
