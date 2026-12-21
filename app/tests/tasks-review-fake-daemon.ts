import { PROTOCOL_VERSION } from "../src/api/constants";
import type { FakeWebSocket } from "../src/api/fake-socket";
import type { ApproveOutcome, ClientMessage, Event, ServerMessage, Task } from "../src/generated";
import {
  handleCheckpointCommand,
  type CheckpointHandlerState,
} from "./tasks-review-checkpoint-handlers";
import { handleReviewerCommand } from "./reviewer-fake-daemon";
import {
  INITIAL_REVIEW_TASKS,
  REVIEW_TASK_CLEAN,
  reviewForTask,
} from "./tasks-review-sample";
import { timelineForTask } from "./tasks-timeline-sample";

export type TasksReviewDaemon = {
  readonly tasks: () => Task[];
  readonly setTasks: (tasks: Task[]) => void;
  readonly lastCommand: () => string | null;
  readonly setApproveOutcome: (outcome: ApproveOutcome) => void;
  readonly setRollbackPaused: (paused: boolean) => void;
  readonly setTimelineTruncated: (truncated: boolean) => void;
  readonly setTimelineFailOnce: (fail: boolean) => void;
  readonly pushTaskSaved: (task: Task) => void;
};

/**
 * Binds fake-socket handlers for the tasks review harness.
 */
export function bindTasksReviewFakeDaemon(args: {
  readonly socket: FakeWebSocket;
  readonly agents: readonly import("../src/generated").Agent[];
  readonly onReady: () => void;
  readonly onCommand?: (type: string) => void;
}): TasksReviewDaemon {
  let tasks = [...INITIAL_REVIEW_TASKS];
  let lastCommand: string | null = null;
  let approveOutcome: ApproveOutcome = {
    type: "done",
    merge: "abcdef0123456789deadbeef",
  };
  const checkpointState: CheckpointHandlerState = {
    lists: new Map(),
    rollbackPaused: true,
  };
  let timelineTruncated = false;
  let timelineFailOnce = false;

  const originalSend = args.socket.send.bind(args.socket);
  args.socket.send = (data: string) => {
    originalSend(data);
    void handle(data);
  };

  async function handle(raw: string): Promise<void> {
    let message: ClientMessage;
    try {
      message = JSON.parse(raw) as ClientMessage;
    } catch {
      return;
    }
    if (message.type === "hello") {
      reply({
        type: "welcome",
        protocol_version: PROTOCOL_VERSION,
        daemon_version: "0.0.0-test",
      });
      queueMicrotask(() => args.onReady());
      return;
    }
    if (message.type !== "request") {
      return;
    }
    const { id, command } = message;
    lastCommand = command.type;
    args.onCommand?.(command.type);
    if (command.type === "list_agents") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "agents", agents: [...args.agents] },
        },
      });
      return;
    }
    if (command.type === "list_tasks") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "tasks", tasks },
        },
      });
      return;
    }
    if (command.type === "get_overlaps") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "overlaps", overlaps: [] },
        },
      });
      return;
    }
    if (command.type === "list_messages") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "messages", messages: [] },
        },
      });
      return;
    }
    if (command.type === "list_pending_permissions") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "permissions", requests: [] },
        },
      });
      return;
    }
    if (command.type === "tail_events") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "agent_events", events: [] },
        },
      });
      return;
    }
    if (command.type === "get_task_review") {
      const task = tasks.find((t) => t.id === command.task);
      if (task == null) {
        reply({
          type: "response",
          id,
          outcome: {
            status: "failure",
            error: { code: "not_found", message: "task not found" },
          },
        });
        return;
      }
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "task_review", review: reviewForTask(task) },
        },
      });
      return;
    }
    if (command.type === "approve_task") {
      const task = tasks.find((t) => t.id === command.task);
      if (task == null || task.status.type !== "review") {
        reply({
          type: "response",
          id,
          outcome: {
            status: "failure",
            error: {
              code: "invalid_transition",
              message: "task is not in review",
            },
          },
        });
        return;
      }
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "approve_outcome", outcome: approveOutcome },
        },
      });
      if (approveOutcome.type === "done") {
        const updated: Task = { ...task, status: { type: "done" } };
        tasks = tasks.map((t) => (t.id === updated.id ? updated : t));
        pushEvent({ type: "task_saved", task: updated });
      }
      return;
    }
    if (command.type === "send_back_task") {
      const task = tasks.find((t) => t.id === command.task);
      if (task == null) {
        reply({
          type: "response",
          id,
          outcome: {
            status: "failure",
            error: { code: "not_found", message: "task not found" },
          },
        });
        return;
      }
      const updated: Task = { ...task, status: { type: "in_progress" } };
      tasks = tasks.map((t) => (t.id === updated.id ? updated : t));
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "task", task: updated },
        },
      });
      pushEvent({ type: "task_saved", task: updated });
      return;
    }
    if (
      handleCheckpointCommand({
        message,
        tasks,
        state: checkpointState,
        reply,
      })
    ) {
      return;
    }
    if (command.type === "get_task_timeline") {
      if (timelineFailOnce) {
        timelineFailOnce = false;
        reply({
          type: "response",
          id,
          outcome: {
            status: "failure",
            error: { code: "internal", message: "timeline unavailable" },
          },
        });
        return;
      }
      const task = tasks.find((t) => t.id === command.task);
      if (task == null) {
        reply({
          type: "response",
          id,
          outcome: {
            status: "failure",
            error: { code: "not_found", message: "task not found" },
          },
        });
        return;
      }
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: {
            type: "task_timeline",
            timeline: timelineForTask(task.id, timelineTruncated),
          },
        },
      });
      return;
    }
    if (handleReviewerCommand({ message, reply })) {
      return;
    }
    reply({
      type: "response",
      id,
      outcome: { status: "success", output: { type: "done" } },
    });
  }

  function reply(message: ServerMessage): void {
    queueMicrotask(() =>
      args.socket.simulateMessage(JSON.stringify(message)),
    );
  }

  function pushEvent(event: Event): void {
    reply({ type: "event", event });
  }

  return {
    tasks: () => tasks,
    setTasks: (next) => {
      tasks = next;
    },
    lastCommand: () => lastCommand,
    setApproveOutcome: (outcome) => {
      approveOutcome = outcome;
    },
    setRollbackPaused: (paused) => {
      checkpointState.rollbackPaused = paused;
    },
    setTimelineTruncated: (truncated) => {
      timelineTruncated = truncated;
    },
    setTimelineFailOnce: (fail) => {
      timelineFailOnce = fail;
    },
    pushTaskSaved: (task) => {
      tasks = tasks.map((t) => (t.id === task.id ? task : t));
      if (!tasks.some((t) => t.id === task.id)) {
        tasks = [...tasks, task];
      }
      pushEvent({ type: "task_saved", task });
    },
  };
}

/** Default clean-merge task id for screenshot seeds. */
export const DEFAULT_SHOT_TASK = REVIEW_TASK_CLEAN;
