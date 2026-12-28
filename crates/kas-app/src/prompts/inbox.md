# Inbox delivery

Unread mailbox items were delivered into this turn. Process them before new work.

## How to read
1. System notes (command results, onboarding) and answers arrive whole. A cut line names the
   call that returns the full text (`read_inbox` with that `id`).
2. Order: Questions and Reports first, then ordinary messages, then low-priority noise.
3. For each item note sender, kind, subject, and whether a reply or task update is required.

## How to act
- **Question:** answer from project overview, tasks, and prior messages. If unsure, ask the user
  through the app path (do not invent an answer). Reply with `send_message` when a peer waits.
- **Report / task complete:** update or close the related task; spawn or reassign follow-ups only
  if the plan needs them.
- **ContractChanged:** open the referenced contract path conceptually via overview/tools; acknowledge
  and adjust assignments if ownership changed.
- **Broadcast:** apply only what concerns your role; ignore the rest.

## Delivery rules (daemon)
- Idle → delivered immediately; Running → after your turn ends; Paused/Stopped → held until resumed
  (a message from the user resumes a paused agent).
- Two agents that only write to each other, with no work in between, get their mail held for a
  while. Do the work, or stop replying; reports, questions, answers and results always arrive.

## Style
Acknowledge briefly what you handled. Prefer tool calls over long prose. Do not re-list the entire
inbox after acting unless something remains unread.
