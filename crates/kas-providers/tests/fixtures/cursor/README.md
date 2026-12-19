# Cursor fixtures (sanitized)

Source: recorded ACP / headless sessions against `cursor-agent`.
Recorded 2026-12-12 against `cursor-agent` (ACP + headless `-p`).

## Contents

| File | Kind | Notes |
|---|---|---|
| `headless.jsonl` | Native stream-json / `-p` | `cursor-agent -p --trust --output-format stream-json`; mapped by headless NDJSON parser |
| `model-catalog.json` | ACP `session/new` models | Sanitized `models.availableModels` from a recorded `basic.jsonl` for catalog discovery tests |

ACP session JSONL recordings stay out of tree until a later replay need brings them in.

## Sanitization rules

Same scrubber as Claude fixtures (`tests/it/common/sanitize/`):

- Absolute home/project paths → `/home/user/...` (toy cwd → `/home/user/repo`)
- Usernames / emails / account labels stripped or replaced with placeholders
- Session / request ids rewritten to stable placeholder UUIDs
- Assistant / thinking text rewritten to generic fixture content (no host MCP banners)

Do not re-copy raw session recordings without the same scrub. CI must never call the live `cursor-agent`; parse tests only read these files.
