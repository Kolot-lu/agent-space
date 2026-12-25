import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import type {
  Agent,
  ClientMessage,
  Event,
  PermissionMode,
  ServerMessage,
} from "../src/generated";
import {
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  WorkspaceScreen,
} from "../src/features/workspace";
import { Button } from "../src/ui";

const COORD = SAMPLE_AGENTS.find((a) => a.kind === "coordinator")!;
const FRONTEND = SAMPLE_AGENTS.find((a) => a.name === "frontend")!;

/**
 * Permission-mode harness: Feed start mode, set_permission_mode, agent detail.
 */
function Harness() {
  const socket = new FakeWebSocket({ autoOpen: true });
  const agents = signal<Agent[]>([]);
  const lastCoord = signal("");
  const lastSetMode = signal("");
  const modeFail = signal(false);
  const ready = signal(false);

  const client = createDaemonClient({
    token: "test-token",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });

  const originalSend = socket.send.bind(socket);
  socket.send = (data: string) => {
    originalSend(data);
    void handleClientMessage(data);
  };

  async function handleClientMessage(raw: string): Promise<void> {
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
      queueMicrotask(() => ready.set(true));
      return;
    }
    if (message.type !== "request") {
      return;
    }
    const { id, command } = message;
    if (command.type === "list_agents") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "agents", agents: agents() },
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
    if (command.type === "send_to_coordinator") {
      const mode = command.permission_mode;
      lastCoord.set(
        mode != null
          ? `${command.project}|${command.text}|${mode}`
          : `${command.project}|${command.text}`,
      );
      reply({
        type: "response",
        id,
        outcome: { status: "success", output: { type: "prompt_delivery", delivery: { type: "sent" } } },
      });
      if (agents().length === 0) {
        const started: Agent = {
          ...COORD,
          permission_mode: mode ?? "manual",
        };
        agents.set([started]);
        pushEvent({ type: "agent_saved", agent: started });
      }
      return;
    }
    if (command.type === "set_permission_mode") {
      lastSetMode.set(`${command.agent}|${command.mode}`);
      if (modeFail()) {
        reply({
          type: "response",
          id,
          outcome: {
            status: "failure",
            error: {
              code: "internal",
              message: "permission mode update failed",
            },
          },
        });
        return;
      }
      const current = agents().find((a) => a.id === command.agent);
      if (current == null) {
        reply({
          type: "response",
          id,
          outcome: {
            status: "failure",
            error: { code: "not_found", message: "agent missing" },
          },
        });
        return;
      }
      const mode = command.mode as PermissionMode;
      const updated: Agent = { ...current, permission_mode: mode };
      agents.set(agents().map((a) => (a.id === updated.id ? updated : a)));
      reply({
        type: "response",
        id,
        outcome: { status: "success", output: { type: "agent", agent: updated } },
      });
      // Merge onto latest agent so a later stop/pause is not overwritten.
      queueMicrotask(() => {
        const latest = agents().find((a) => a.id === command.agent);
        if (latest == null) {
          return;
        }
        const merged: Agent = { ...latest, permission_mode: mode };
        agents.set(agents().map((a) => (a.id === merged.id ? merged : a)));
        pushEvent({ type: "agent_saved", agent: merged });
      });
      return;
    }
    if (
      command.type === "send_input" ||
      command.type === "pause_agent" ||
      command.type === "resume_agent" ||
      command.type === "stop_agent" ||
      command.type === "answer_permission"
    ) {
      if (
        command.type === "pause_agent" ||
        command.type === "resume_agent" ||
        command.type === "stop_agent"
      ) {
        const current = agents().find((a) => a.id === command.agent);
        if (current != null) {
          const nextStatus =
            command.type === "pause_agent"
              ? ({ type: "paused" } as const)
              : command.type === "resume_agent"
                ? ({ type: "running" } as const)
                : ({ type: "stopped" } as const);
          const updated: Agent = { ...current, status: nextStatus };
          agents.set(agents().map((a) => (a.id === updated.id ? updated : a)));
          reply({
            type: "response",
            id,
            outcome: {
              status: "success",
              output: { type: "agent", agent: updated },
            },
          });
          pushEvent({ type: "agent_saved", agent: updated });
          return;
        }
      }
      reply({
        type: "response",
        id,
        outcome: { status: "success", output: { type: "done" } },
      });
    }
  }

  function reply(message: ServerMessage): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
  }

  function pushEvent(event: Event): void {
    reply({ type: "event", event });
  }

  function loadWorkers(): void {
    agents.set([
      { ...COORD, permission_mode: "manual" },
      { ...FRONTEND, status: { type: "running" }, permission_mode: "manual" },
    ]);
    for (const agent of agents()) {
      pushEvent({ type: "agent_saved", agent });
    }
  }

  function failNextMode(): void {
    modeFail.set(true);
  }

  function allowMode(): void {
    modeFail.set(false);
  }

  client.start();

  return (
    <View class="flex-1">
      <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border flex-none flex-wrap">
        <Button
          label="Load workers"
          size="sm"
          testID="perm-mode-load-workers"
          onPress={loadWorkers}
        />
        <Button
          label="Fail next mode"
          size="sm"
          testID="perm-mode-fail-next"
          onPress={failNextMode}
        />
        <Button
          label="Allow mode"
          size="sm"
          testID="perm-mode-allow"
          onPress={allowMode}
        />
        <Text testID="perm-mode-last-coord" class="text-[12px] text-muted-foreground">
          {lastCoord() || "(no send)"}
        </Text>
        <Text testID="perm-mode-last-set" class="text-[12px] text-muted-foreground">
          {lastSetMode() || "(no set)"}
        </Text>
      </View>
      <If when={ready()}>
        <View class="flex-1 min-h-0">
          <WorkspaceScreen
            project={SAMPLE_WORKSPACE_PROJECT}
            client={client}
            onBack={() => undefined}
          />
        </View>
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
