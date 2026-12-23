import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import {
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  WorkspaceScreen,
} from "../src/features/workspace";
import {
  SAMPLE_MODELS,
  SAMPLE_PROVIDERS,
} from "../src/features/settings/sample-models";
import type {
  Agent,
  ClientMessage,
  Command,
  CommandOutput,
  ServerMessage,
} from "../src/generated";
import {
  SAMPLE_SETUP_STATUSES,
  createProviderSetupStore,
  setupProviderIsReady,
} from "../src/features/providers";
import { Button } from "../src/ui";

const NEW_ID = "ffffffff-ffff-4fff-8fff-ffffffffffff";

/**
 * Workspace harness for the new-agent sheet: resolve_model, catalogs, spawn_agent.
 */
function Harness() {
  const socket = new FakeWebSocket({ autoOpen: true });
  const agents = signal<Agent[]>([...SAMPLE_AGENTS]);
  const ready = signal(false);
  const lastResolve = signal("");
  const lastSpawn = signal("");
  let failNextSpawn = false;

  const client = createDaemonClient({
    token: "test-token",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });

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
      queueMicrotask(() => ready.set(true));
      return;
    }
    if (message.type !== "request") {
      return;
    }
    const { id, command } = message;
    if (command.type === "list_agents") {
      replyOk(id, { type: "agents", agents: agents() });
      return;
    }
    if (command.type === "list_pending_permissions") {
      replyOk(id, { type: "permissions", requests: [] });
      return;
    }
    if (command.type === "list_messages") {
      replyOk(id, { type: "messages", messages: [] });
      return;
    }
    if (command.type === "list_tasks") {
      replyOk(id, { type: "tasks", tasks: [] });
      return;
    }
    if (command.type === "tail_events") {
      replyOk(id, { type: "agent_events", events: [] });
      return;
    }
    if (command.type === "list_providers") {
      replyOk(id, { type: "providers", providers: [...SAMPLE_PROVIDERS] });
      return;
    }
    if (command.type === "list_models") {
      const models = [...(SAMPLE_MODELS[command.provider] ?? [])];
      replyOk(id, { type: "models", provider: command.provider, models, source: "fallback" });
      return;
    }
    if (command.type === "resolve_model") {
      lastResolve.set(JSON.stringify(command));
      replyOk(id, { type: "model", model: resolvedModel(command.role) });
      return;
    }
    if (command.type === "spawn_agent") {
      lastSpawn.set(JSON.stringify(command));
      if (failNextSpawn) {
        failNextSpawn = false;
        reply({
          type: "response",
          id,
          outcome: {
            status: "failure",
            error: { code: "bad_request", message: "role is not allowed" },
          },
        });
        return;
      }
      const created = spawnedAgent(command);
      agents.set([...agents(), created]);
      replyOk(id, { type: "agent", agent: created });
      return;
    }
    reply({
      type: "response",
      id,
      outcome: {
        status: "failure",
        error: { code: "bad_request", message: `unhandled ${command.type}` },
      },
    });
  }

  function reply(message: ServerMessage): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
  }

  function replyOk(id: number, output: CommandOutput): void {
    reply({
      type: "response",
      id,
      outcome: { status: "success", output },
    });
  }

  client.start();

  // Claude is signed out; the sign-in button of the card signs it in without a daemon.
  const providerSetup = createProviderSetupStore();
  providerSetup.seed([SAMPLE_SETUP_STATUSES.needs_sign_in!]);
  providerSetup.signIn = async () => {
    providerSetup.seed([SAMPLE_SETUP_STATUSES.ready!]);
    return SAMPLE_SETUP_STATUSES.ready!;
  };

  return (
    <View class="flex-1 bg-background">
      <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border flex-none">
        <Button
          label="Fail next spawn"
          size="sm"
          testID="new-agent-fail-next"
          onPress={() => {
            failNextSpawn = true;
          }}
        />
        <Text testID="new-agent-last-resolve" class="text-[11px] text-muted-foreground">
          {lastResolve()}
        </Text>
        <Text testID="new-agent-last-spawn" class="text-[11px] text-muted-foreground">
          {lastSpawn()}
        </Text>
      </View>
      <If when={ready()}>
        <View class="flex-1 min-h-0">
          <WorkspaceScreen
            client={client}
            project={SAMPLE_WORKSPACE_PROJECT}
            providerSetup={providerSetup}
            isReady={(provider) =>
              setupProviderIsReady(providerSetup.statusOf(provider))
            }
          />
        </View>
      </If>
    </View>
  );
}

function resolvedModel(role: string): { provider: string; model: string } {
  if (role === "backend") {
    return { provider: "claude", model: "sonnet" };
  }
  return { provider: "claude", model: "opus" };
}

function spawnedAgent(command: Command): Agent {
  if (command.type !== "spawn_agent") {
    throw new Error("expected spawn_agent");
  }
  return {
    id: NEW_ID,
    project_id: command.project,
    name: command.agent.name,
    role: command.agent.role,
    kind: command.agent.kind,
    model: command.agent.model,
    permission_mode: command.agent.permission_mode,
    status: { type: "idle" },
    token_usage: { input: 0, output: 0, cache_read: 0, cache_write: 0 },
  };
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
