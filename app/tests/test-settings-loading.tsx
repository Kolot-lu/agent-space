import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import type { ClientMessage, CommandOutput, ModelSettings, ServerMessage } from "../src/generated";
import { ModelsSettingsScreen } from "../src/features/settings";
import {
  SAMPLE_CATALOG_PROVIDERS,
  SAMPLE_MODELS,
  sampleModelSettings,
} from "../src/features/settings/sample-models";

const PROVIDER_DELAY_MS = 30_000;

/**
 * Models settings harness that delays `list_providers` so the loading indicator stays visible.
 */
function Harness() {
  const socket = new FakeWebSocket({ autoOpen: true });
  const ready = signal(false);
  const stored = { settings: sampleModelSettings() };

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
    if (command.type === "list_providers") {
      setTimeout(() => {
        replyOk(id, {
          type: "providers",
          providers: [...SAMPLE_CATALOG_PROVIDERS],
        });
      }, PROVIDER_DELAY_MS);
      return;
    }
    if (command.type === "list_models") {
      const models = [...(SAMPLE_MODELS[command.provider] ?? [])];
      replyOk(id, { type: "models", provider: command.provider, models, source: "fallback" });
      return;
    }
    if (command.type === "get_model_settings") {
      replySettings(id);
    }
  }

  function snapshot(): ModelSettings {
    return JSON.parse(JSON.stringify(stored.settings)) as ModelSettings;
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

  function replySettings(id: number): void {
    reply({
      type: "response",
      id,
      outcome: {
        status: "success",
        output: { type: "model_settings", settings: snapshot() },
      },
    });
  }

  client.start();

  return (
    <View class="flex-1 bg-background">
      <If when={ready()}>
        <View class="flex-1 min-h-0">
          <ModelsSettingsScreen client={client} />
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
