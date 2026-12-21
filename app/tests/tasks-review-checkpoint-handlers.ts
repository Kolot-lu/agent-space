import type {
  Checkpoint,
  ClientMessage,
  ErrorCode,
  RequestId,
  ServerMessage,
  Task,
  TaskCheckpoints,
} from "../src/generated";
import {
  SAMPLE_CHECKPOINT_DIFF,
  checkpointsForTask,
} from "./tasks-review-checkpoints-sample";

type RequestMessage = Extract<ClientMessage, { type: "request" }>;

export type CheckpointHandlerState = {
  readonly lists: Map<string, TaskCheckpoints>;
  rollbackPaused: boolean;
};

/**
 * Handles list / create / diff / rollback checkpoint commands for the review fake.
 * Returns true when the command was handled.
 */
export function handleCheckpointCommand(args: {
  readonly message: RequestMessage;
  readonly tasks: Task[];
  readonly state: CheckpointHandlerState;
  readonly reply: (message: ServerMessage) => void;
}): boolean {
  const { command, id } = args.message;
  if (command.type === "list_checkpoints") {
    const task = args.tasks.find((t) => t.id === command.task);
    if (task == null) {
      fail(args.reply, id, "not_found", "task not found");
      return true;
    }
    const cached = args.state.lists.get(task.id);
    const payload = cached ?? checkpointsForTask(task);
    if (cached == null) {
      args.state.lists.set(task.id, payload);
    }
    args.reply({
      type: "response",
      id,
      outcome: {
        status: "success",
        output: { type: "task_checkpoints", checkpoints: payload },
      },
    });
    return true;
  }
  if (command.type === "create_checkpoint") {
    handleCreate(args, command.task, command.label, id);
    return true;
  }
  if (command.type === "checkpoint_diff") {
    args.reply({
      type: "response",
      id,
      outcome: {
        status: "success",
        output: { type: "file_changes", files: SAMPLE_CHECKPOINT_DIFF },
      },
    });
    return true;
  }
  if (command.type === "rollback_checkpoint") {
    handleRollback(args, command.task, command.number, id);
    return true;
  }
  return false;
}

function handleCreate(
  args: {
    readonly tasks: Task[];
    readonly state: CheckpointHandlerState;
    readonly reply: (message: ServerMessage) => void;
  },
  taskId: string,
  label: string,
  id: RequestId,
): void {
  const task = args.tasks.find((t) => t.id === taskId);
  if (task == null) {
    fail(args.reply, id, "not_found", "task not found");
    return;
  }
  const current = args.state.lists.get(task.id) ?? checkpointsForTask(task);
  if (current.target.type !== "worktrees" || current.target.repos.length === 0) {
    fail(
      args.reply,
      id,
      "bad_request",
      "checkpoints need an agent working in its own worktree",
    );
    return;
  }
  const primary = current.target.repos[0]!;
  const nextNumber = (primary.list.items[0]?.number ?? 0) + 1;
  const created: Checkpoint = {
    number: nextNumber,
    label,
    created_at: Math.floor(Date.now() / 1000),
    commit: `c${nextNumber.toString().padStart(39, "0")}`,
    head: `h${nextNumber.toString().padStart(39, "0")}`,
    files: 1,
    added: 4,
    removed: 0,
  };
  args.state.lists.set(task.id, {
    ...current,
    target: {
      type: "worktrees",
      repos: [
        {
          ...primary,
          list: {
            items: [created, ...primary.list.items],
            current: nextNumber,
          },
        },
        ...current.target.repos.slice(1),
      ],
    },
  });
  args.reply({
    type: "response",
    id,
    outcome: {
      status: "success",
      output: { type: "checkpoint", checkpoint: created },
    },
  });
}

function handleRollback(
  args: {
    readonly tasks: Task[];
    readonly state: CheckpointHandlerState;
    readonly reply: (message: ServerMessage) => void;
  },
  taskId: string,
  number: number,
  id: RequestId,
): void {
  const task = args.tasks.find((t) => t.id === taskId);
  if (task == null) {
    fail(args.reply, id, "not_found", "task not found");
    return;
  }
  if (task.status.type === "done") {
    fail(
      args.reply,
      id,
      "bad_request",
      "the task is merged; roll back is no longer available",
    );
    return;
  }
  const current = args.state.lists.get(task.id) ?? checkpointsForTask(task);
  if (current.target.type !== "worktrees" || current.target.repos.length === 0) {
    fail(
      args.reply,
      id,
      "bad_request",
      "checkpoints need an agent working in its own worktree",
    );
    return;
  }
  const primary = current.target.repos[0]!;
  const target = primary.list.items.find((c) => c.number === number);
  if (target == null) {
    fail(args.reply, id, "not_found", "checkpoint not found");
    return;
  }
  const nextNumber = (primary.list.items[0]?.number ?? 0) + 1;
  const backup: Checkpoint = {
    number: nextNumber,
    label: `Backup before rolling back to “${target.label}”`,
    created_at: Math.floor(Date.now() / 1000),
    commit: `b${nextNumber.toString().padStart(39, "0")}`,
    head: `h${nextNumber.toString().padStart(39, "0")}`,
    files: 1,
    added: 0,
    removed: 0,
  };
  args.state.lists.set(task.id, {
    ...current,
    target: {
      type: "worktrees",
      repos: [
        {
          ...primary,
          list: {
            items: [backup, ...primary.list.items],
            current: number,
          },
        },
        ...current.target.repos.slice(1),
      ],
    },
  });
  args.reply({
    type: "response",
    id,
    outcome: {
      status: "success",
      output: {
        type: "rollback_outcome",
        outcome: {
          backup,
          paused_agent: args.state.rollbackPaused,
        },
      },
    },
  });
}

function fail(
  reply: (message: ServerMessage) => void,
  id: RequestId,
  code: ErrorCode,
  message: string,
): void {
  reply({
    type: "response",
    id,
    outcome: {
      status: "failure",
      error: { code, message },
    },
  });
}
