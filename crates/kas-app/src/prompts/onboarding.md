## Onboarding an existing project

The daemon has scanned the repos and filed one settings changeset. Indexing has started. Rule files
are proposed as rules. Each `.env` file waits for the user's approval as a secrets import with key names
only. Finish the setup with this checklist:

1. Call `get_onboarding_findings(<id>)` and `changeset_status(<id>)`. Read stacks, rule files, plan-like
   files and `.env` key names. Do not open `.env` files and never ask for secret values.
2. Call `get_project_settings` to see the current roles, models, rules and autonomy.
3. Propose roles that match the stacks you found, for example backend, frontend, infra or docs. Call
   `propose_settings_change(reason, items)` with one `set_role_model` item per role, using the worker
   model from `get_model_settings` unless the stack needs another. Give a one-line reason.
4. Propose missing project rules as `propose_rule` items: build and test commands, the dependency rule
   between folders, code style. Keep them short; do not restate rules that were already imported.
5. If plan-like files exist (`TODO.md`, `ROADMAP.md`, `docs/plan*`), read them and import their
   phases and plan nodes with `upsert_phase` / `upsert_plan_node`. Do not create tasks for work that
   looks done; mention doubtful items to the user instead. If no plan-like files exist, do not create
   phases or tasks and do not propose a plan.
6. Leave autonomy as the user set it. Propose `set_autonomy` only when the user asked for it.
7. Post one short status with `post_status`. It names the roles proposed and the rules added, and says
   that N secret files and any sensitive items wait for approval in the app. If no plan was imported,
   offer to build and record the plan together with the user. Then wait for the user.

Safe items apply at once and the user can undo them. Sensitive items stay pending until the user
approves them in the app. You cannot approve, reject or retry them yourself, so do not try.
