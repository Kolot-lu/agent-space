import type {
  ClientMessage,
  MergeEntryDto,
  Project,
  ServerMessage,
} from "../src/generated";

type RequestMessage = Extract<ClientMessage, { type: "request" }>;

export type MergeQueueFakeState = {
  entries: MergeEntryDto[];
  project: Project;
};

/** Applies one live queue change to the fake snapshot. */
export function applyQueueChange(
  entries: MergeEntryDto[],
  entry: MergeEntryDto,
): MergeEntryDto[] {
  const next = entries.map((item) => (item.id === entry.id ? entry : item));
  if (next.some((item) => item.id === entry.id)) {
    return next;
  }
  return [...next, entry];
}

/**
 * Handles merge-queue commands for the tasks-review fake daemon.
 * Returns true when the command was handled.
 */
export function handleMergeQueueCommand(args: {
  readonly message: RequestMessage;
  readonly state: MergeQueueFakeState;
  readonly reply: (message: ServerMessage) => void;
}): boolean {
  const { command, id } = args.message;
  if (command.type === "list_projects") {
    args.reply({
      type: "response",
      id,
      outcome: {
        status: "success",
        output: { type: "projects", projects: [args.state.project] },
      },
    });
    return true;
  }
  if (command.type === "get_merge_queue") {
    args.reply({
      type: "response",
      id,
      outcome: {
        status: "success",
        output: { type: "merge_queue", entries: args.state.entries },
      },
    });
    return true;
  }
  if (command.type === "retry_merge") {
    const current = args.state.entries.find((entry) => entry.id === command.entry);
    const updated: MergeEntryDto =
      current == null
        ? retryPlaceholder(command.entry, args.state.project.id)
        : { ...current, step: { type: "queued" }, updated_at: current.updated_at + 1 };
    args.state.entries = args.state.entries.map((entry) =>
      entry.id === updated.id ? updated : entry,
    );
    args.reply({
      type: "response",
      id,
      outcome: {
        status: "success",
        output: { type: "merge_entry", entry: updated },
      },
    });
    return true;
  }
  if (command.type === "cancel_merge") {
    args.state.entries = args.state.entries.map((entry) =>
      entry.task === command.task
        ? { ...entry, step: { type: "cancelled" } }
        : entry,
    );
    args.reply({
      type: "response",
      id,
      outcome: { status: "success", output: { type: "done" } },
    });
    return true;
  }
  if (command.type === "get_command_output") {
    args.reply({
      type: "response",
      id,
      outcome: {
        status: "success",
        output: {
          type: "command_lines",
          lines: ["error: fmt failed", "src/lib.rs"],
        },
      },
    });
    return true;
  }
  return false;
}

function retryPlaceholder(id: string, project: string): MergeEntryDto {
  return {
    id,
    project,
    task: "11111111-1111-4111-8111-111111111201",
    repo: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa01",
    repo_name: "backend",
    branch: "kas/backend/retry",
    target: "main",
    step: { type: "queued" },
    attempts: 0,
    queued_at: 1,
    updated_at: 2,
  };
}
