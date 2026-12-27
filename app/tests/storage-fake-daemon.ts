import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import { sampleAgent } from "../src/api/sample-agent";
import {
  emptyStorageReport,
  sampleStorageReport,
  scanningStorageReport,
  SAMPLE_AGENT_BACKEND,
  SAMPLE_AGENT_FRONTEND,
  SAMPLE_AGENT_TESTS,
} from "../src/features/storage/sample";
import type {
  Agent,
  CleanupOutcome,
  CleanupRequest,
  ClientMessage,
  Command,
  Project,
  ServerMessage,
  StorageItem,
  StorageReport,
} from "../src/generated";
import { defaultResourceView } from "./resources-default-view";

export const LANDING_PROJECT_ID = "22222222-2222-4222-8222-222222222222";

const AGENTS: Agent[] = [
  sampleAgent({ id: SAMPLE_AGENT_TESTS, name: "tests", role: "tests" }),
  sampleAgent({ id: SAMPLE_AGENT_BACKEND, name: "backend", role: "backend" }),
  sampleAgent({ id: SAMPLE_AGENT_FRONTEND, name: "frontend", role: "frontend" }),
];

const DEFAULT_BUDGET = 92 * 1024 * 1024 * 1024;
export const BUDGET_ERROR = "the budget could not be saved: settings are not available";

export type StorageFakeState = {
  report: StorageReport;
  project: Project;
  getStorageCount: number;
};

/** In-memory daemon for Storage screens and navigation tests. */
export function bindStorageFakeDaemon(options: {
  readonly socket: FakeWebSocket;
  readonly state: StorageFakeState;
  readonly view: string;
  readonly onCommand: (command: Command) => void;
}): { pushChanged: () => void } {
  const { socket, state } = options;

  function reply(message: ServerMessage): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
  }

  function replyOk(id: number, output: object): void {
    reply({
      type: "response",
      id,
      outcome: { status: "success", output: output as never },
    });
  }

  function pushChanged(): void {
    reply({
      type: "event",
      event: { type: "storage_changed", project_id: state.project.id },
    });
  }

  const originalSend = socket.send.bind(socket);
  socket.send = (data: string) => {
    originalSend(data);
    handleClientMessage(data);
  };

  function handleClientMessage(raw: string): void {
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
      return;
    }
    if (message.type !== "request") {
      return;
    }
    const { id, command } = message;
    options.onCommand(command);
    answer(id, command);
  }

  function answer(id: number, command: Command): void {
    if (command.type === "get_storage" || command.type === "rescan_storage") {
      state.getStorageCount += 1;
      replyOk(id, {
        type: "storage",
        report: reportForProject(command.project_id, state, options.view),
      });
      return;
    }
    if (command.type === "dismiss_storage_request") {
      state.report = clearApproval(state.report, command.item_id);
      replyOk(id, { type: "storage", report: state.report });
      pushChanged();
      return;
    }
    if (command.type === "set_build_budget") {
      answerBudget(id, command.bytes);
      return;
    }
    if (command.type === "list_agents") {
      replyOk(id, { type: "agents", agents: AGENTS });
      return;
    }
    if (command.type === "list_messages") {
      replyOk(id, { type: "messages", messages: [] });
      return;
    }
    if (command.type === "list_pending_permissions") {
      replyOk(id, { type: "permissions", requests: [] });
      return;
    }
    if (command.type === "list_providers") {
      replyOk(id, { type: "providers", providers: [] });
      return;
    }
    if (command.type === "get_resources") {
      replyOk(id, { type: "resources", view: defaultResourceView() });
      return;
    }
    if (command.type === "list_tasks") {
      replyOk(id, { type: "tasks", tasks: [] });
      return;
    }
    if (command.type === "cleanup_storage") {
      const outcome = cleanupOutcome(command.request, state.report);
      state.report = applyCleanup(state.report, outcome);
      replyOk(id, { type: "cleanup", outcome });
      pushChanged();
      return;
    }
    if (command.type === "update_project") {
      answerUpdate(id, command);
    }
  }

  function answerBudget(id: number, bytes: number | undefined): void {
    if (options.view === "buildError") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "failure",
          error: { code: "bad_request", message: BUDGET_ERROR },
        },
      });
      return;
    }
    const output = state.report.build_output;
    if (output != null) {
      state.report = {
        ...state.report,
        build_output: {
          ...output,
          budget_bytes: bytes ?? DEFAULT_BUDGET,
          budget_is_default: bytes == null,
        },
      };
    }
    replyOk(id, { type: "done" });
  }

  function answerUpdate(
    id: number,
    command: Extract<Command, { type: "update_project" }>,
  ): void {
    const path = command.storage_path;
    if (path != null && path !== "" && !path.startsWith("/")) {
      reply({
        type: "response",
        id,
        outcome: {
          status: "failure",
          error: {
            code: "bad_request",
            message: "storage_path must be an absolute path",
          },
        },
      });
      return;
    }
    state.project = {
      ...state.project,
      storage_path: path ?? undefined,
    };
    state.report = {
      ...state.report,
      root: path != null && path !== "" ? path : "/tmp/shop-api/.kas",
    };
    replyOk(id, { type: "project", project: state.project });
  }

  return { pushChanged };
}

function reportForProject(
  projectId: string,
  state: StorageFakeState,
  view: string,
): StorageReport {
  if (projectId === LANDING_PROJECT_ID) {
    return scanningStorageReport({
      project_id: LANDING_PROJECT_ID,
      root: "/tmp/landing/.kas",
    });
  }
  if (view === "refetch" && state.getStorageCount > 1) {
    return emptyStorageReport({ project_id: state.project.id });
  }
  return { ...state.report, project_id: projectId };
}

function cleanupOutcome(
  request: CleanupRequest,
  report: StorageReport,
): CleanupOutcome {
  if (request === "all_free" || request === "all_free_and_auto") {
    const dropAuto = request === "all_free_and_auto";
    const removed = report.items
      .filter(
        (item) =>
          item.class.type === "free" ||
          (dropAuto && item.class.type === "auto"),
      )
      .map((item) => item.id);
    const kept = report.items
      .filter((item) => item.class.type === "keep")
      .map((item) => ({
        id: item.id,
        reason: item.class.type === "keep" ? item.class.reason : "in_use",
      }));
    const freed = report.items
      .filter((item) => removed.includes(item.id))
      .reduce((sum, item) => sum + item.bytes, 0);
    return { removed, freed_bytes: freed, kept, needs_approval: [] };
  }
  const item = findItem(report.items, request.item);
  return {
    removed: item != null ? [item.id] : [],
    freed_bytes: item?.bytes ?? 0,
    kept: [],
    needs_approval: [],
  };
}

function applyCleanup(
  report: StorageReport,
  outcome: CleanupOutcome,
): StorageReport {
  const gone = new Set(outcome.removed);
  const items = report.items
    .filter((item) => !gone.has(item.id))
    .map((item) => ({
      ...item,
      children: item.children.filter((child) => !gone.has(child.id)),
    }));
  return sampleStorageReport({
    ...report,
    items,
    total_bytes: items.reduce((sum, item) => sum + item.bytes, 0),
    free_bytes: classBytes(items, "free"),
    auto_bytes: classBytes(items, "auto"),
    keep_bytes: classBytes(items, "keep"),
  });
}

function clearApproval(report: StorageReport, itemId: string): StorageReport {
  const clear = (item: StorageItem): StorageItem => ({
    ...item,
    approval_requested_by:
      item.id === itemId ? undefined : item.approval_requested_by,
    children: item.children.map(clear),
  });
  return { ...report, items: report.items.map(clear) };
}

function findItem(
  items: readonly StorageItem[],
  id: string,
): StorageItem | undefined {
  for (const item of items) {
    if (item.id === id) {
      return item;
    }
    const child = item.children.find((row) => row.id === id);
    if (child != null) {
      return child;
    }
  }
  return undefined;
}

function classBytes(
  items: readonly StorageItem[],
  kind: StorageItem["class"]["type"],
): number {
  return items.reduce((sum, item) => {
    const self = item.class.type === kind ? item.bytes - childBytes(item) : 0;
    const nested = item.children.reduce(
      (inner, child) =>
        inner + (child.class.type === kind ? child.bytes : 0),
      0,
    );
    return sum + self + nested;
  }, 0);
}

function childBytes(item: StorageItem): number {
  return item.children.reduce((sum, child) => sum + child.bytes, 0);
}
