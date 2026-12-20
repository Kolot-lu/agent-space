import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import type { MemoryKind, MemoryRecordView, SearchKind } from "../src/api";
import type {
  ClientMessage,
  Command,
  MemoryStatus,
  ResourceView,
  SemanticSearchStatus,
  ServerMessage,
} from "../src/generated";
import { SAMPLE_AGENTS } from "../src/features/workspace";
import { SAMPLE_D9_ID, sampleMemoryRecords } from "./memory-records-sample";
import {
  liveRecord,
  newRecord,
  searchView,
  supersedeRecord,
} from "./memory-fake-records";
import { sampleMemoryStatus, sampleSwitch } from "./memory-sample";
import { defaultResourceView } from "./resources-default-view";

export type MemoryFakeState = {
  memory: MemoryStatus;
  snapshot: SemanticSearchStatus;
  resources: ResourceView;
  records: MemoryRecordView[];
  emptyRecords?: boolean;
};

/**
 * In-memory daemon for Memory and Data semantic-search tests.
 */
export function bindMemoryFakeDaemon(options: {
  readonly socket: FakeWebSocket;
  readonly state: MemoryFakeState;
  readonly onCommand?: (command: Command) => void;
}): {
  pushIndexProgress: (embedded: number, total: number) => void;
  pushResources: (view: ResourceView) => void;
  pushSwitch: (status: SemanticSearchStatus) => void;
  pushMemoryChanged: () => void;
} {
  const { socket, state } = options;
  let nextId = 1;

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

  function replyFail(
    id: number,
    message: string,
    code: "bad_request" | "invalid_transition" = "bad_request",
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
    options.onCommand?.(command);
    const wire = command as unknown as { type: string } & Record<string, unknown>;
    if (handleRecords(id, wire)) {
      return;
    }
    if (command.type === "memory_status") {
      replyOk(id, { type: "memory_status", status: state.memory });
      return;
    }
    if (command.type === "get_semantic_search") {
      replyOk(id, { type: "semantic_search", status: state.snapshot });
      return;
    }
    if (command.type === "set_semantic_search") {
      state.snapshot = {
        ...state.snapshot,
        enabled: command.enabled,
        embedder: command.enabled
          ? state.snapshot.embedder.state === "disabled" ||
            state.snapshot.embedder.state === "failed"
            ? { state: "not_downloaded" }
            : state.snapshot.embedder
          : { state: "disabled" },
      };
      state.memory = { ...state.memory, embedder: state.snapshot.embedder };
      replyOk(id, { type: "semantic_search", status: state.snapshot });
      return;
    }
    if (command.type === "get_resources") {
      replyOk(id, { type: "resources", view: state.resources });
      return;
    }
    if (command.type === "list_agents") {
      replyOk(id, { type: "agents", agents: SAMPLE_AGENTS });
    }
  }

  function handleRecords(
    id: number,
    command: { type: string } & Record<string, unknown>,
  ): boolean {
    if (command.type === "search_memory") {
      const query = String(command.query ?? "");
      const kinds = (command.kinds as SearchKind[] | undefined) ?? [];
      replyOk(id, {
        type: "memory_search",
        results: searchView(state, query, kinds),
      });
      return true;
    }
    if (command.type === "get_memory_record") {
      const found = liveRecord(state, String(command.record_id ?? ""));
      if (found == null) {
        replyFail(id, "Record not found.");
        return true;
      }
      replyOk(id, { type: "memory_record", record: found });
      return true;
    }
    if (command.type === "remember_memory_record") {
      const title = String(command.title ?? "").trim();
      const body = String(command.body ?? "").trim();
      if (title === "" || body === "") {
        replyFail(id, "Title and body are required.");
        return true;
      }
      if (title === "Reject me") {
        replyFail(id, "Title must be unique.");
        return true;
      }
      const created = newRecord({
        id: `rec-new-${nextId++}`,
        kind: command.kind as MemoryKind,
        title,
        body,
        tags: (command.tags as string[] | undefined) ?? [],
      });
      state.records = [created, ...state.records];
      state.memory = { ...state.memory, records: state.records.length };
      replyOk(id, { type: "memory_record", record: created });
      pushChanged();
      return true;
    }
    if (command.type === "supersede_memory_record") {
      const current = liveRecord(state, String(command.record_id ?? ""));
      const body = String(command.body ?? "").trim();
      if (current == null) {
        replyFail(id, "Record not found.");
        return true;
      }
      if (body === "") {
        replyFail(id, "Body is required.");
        return true;
      }
      const next = supersedeRecord(current, body, `rec-new-${nextId++}`);
      state.records = state.records.map((item) =>
        item.id === current.id ? next : item,
      );
      replyOk(id, { type: "memory_record", record: next });
      pushChanged();
      return true;
    }
    if (command.type === "retire_memory_record") {
      const current = liveRecord(state, String(command.record_id ?? ""));
      if (current == null) {
        replyFail(id, "Record not found.");
        return true;
      }
      if (current.id === SAMPLE_D9_ID) {
        replyFail(id, "This record cannot be retired.", "invalid_transition");
        return true;
      }
      const retired: MemoryRecordView = { ...current, status: "retired" };
      state.records = state.records.filter((item) => item.id !== current.id);
      state.memory = { ...state.memory, records: state.records.length };
      replyOk(id, { type: "memory_record", record: retired });
      pushChanged();
      return true;
    }
    return false;
  }

  function pushChanged(): void {
    reply({
      type: "event",
      event: {
        type: "memory_changed",
        project: "11111111-1111-4111-8111-111111111111",
      },
    } as ServerMessage);
  }

  return {
    pushIndexProgress: (embedded, total) => {
      state.memory = {
        ...state.memory,
        vectors_embedded: embedded,
        vectors_total: total,
      };
      reply({
        type: "event",
        event: {
          type: "memory_index_progress",
          project: "11111111-1111-4111-8111-111111111111",
          embedded,
          total,
        },
      } as ServerMessage);
    },
    pushResources: (view) => {
      state.resources = view;
      reply({
        type: "event",
        event: { type: "resources_changed", view },
      } as ServerMessage);
    },
    pushSwitch: (status) => {
      state.snapshot = status;
      reply({
        type: "event",
        event: { type: "semantic_search_changed", status },
      } as ServerMessage);
    },
    pushMemoryChanged: () => {
      pushChanged();
    },
  };
}

export function defaultMemoryFakeState(
  overrides: Partial<MemoryFakeState> = {},
): MemoryFakeState {
  const records =
    overrides.emptyRecords === true
      ? []
      : (overrides.records ?? sampleMemoryRecords());
  return {
    memory: sampleMemoryStatus({ records: records.length }),
    snapshot: sampleSwitch(),
    resources: defaultResourceView(),
    ...overrides,
    records: overrides.records ?? records,
  };
}
