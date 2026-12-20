import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import type {
  ClientMessage,
  Command,
  MemoryStatus,
  ResourceView,
  SemanticSearchStatus,
  ServerMessage,
} from "../src/generated";
import { sampleMemoryStatus, sampleSwitch } from "./memory-sample";
import { defaultResourceView } from "./resources-default-view";

export type MemoryFakeState = {
  memory: MemoryStatus;
  snapshot: SemanticSearchStatus;
  resources: ResourceView;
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
} {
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
    }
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
  };
}

export function defaultMemoryFakeState(
  overrides: Partial<MemoryFakeState> = {},
): MemoryFakeState {
  return {
    memory: sampleMemoryStatus(),
    snapshot: sampleSwitch(),
    resources: defaultResourceView(),
    ...overrides,
  };
}
