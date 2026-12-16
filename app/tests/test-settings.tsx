import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import type { ClientMessage, CommandOutput, ModelSettings, Project, ServerMessage } from "../src/generated";
import { ModelsSettingsScreen, ProjectAgentsSettings } from "../src/features/settings";
import {
  SAMPLE_CATALOG_PROVIDERS,
  SAMPLE_CURSOR_AUTO_ROLES,
  SAMPLE_MODELS,
  sampleModelSettings,
} from "../src/features/settings/sample-models";
import { Button } from "../src/ui";

function providerIsReady(provider: string): boolean {
  return provider === "claude";
}

const PROJECT: Project = {
  id: "11111111-1111-4111-8111-111111111111",
  name: "shop-api",
  created_at: 1_700_000_000_000,
  root: "/tmp/shop-api",
  icon: { kind: "monogram" },
  isolation: "in_place",
  coordinator_can_edit_identity: true,
  repos: [],
};

/**
 * Settings harness: fake daemon with MCP and non-MCP providers,
 * models that do and do not list reasoning efforts.
 */
function Harness() {
  const socket = new FakeWebSocket({ autoOpen: true });
  const ready = signal(false);
  const page = signal<"global" | "project">("global");
  const lastCommand = signal("(none)");
  const failNextGlobal = signal(false);
  const stored = { settings: sampleModelSettings() };

  function pushModelSettingsChanged(project?: string): void {
    reply({
      type: "event",
      event:
        project == null
          ? { type: "model_settings_changed" }
          : { type: "model_settings_changed", project },
    });
  }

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
    lastCommand.set(JSON.stringify(command));
    if (command.type === "list_providers") {
      replyOk(id, { type: "providers", providers: [...SAMPLE_CATALOG_PROVIDERS] });
      return;
    }
    if (command.type === "list_models") {
      const models = [...(SAMPLE_MODELS[command.provider] ?? [])];
      replyOk(id, { type: "models", provider: command.provider, models, source: "fallback" });
      return;
    }
    if (command.type === "get_model_settings") {
      replySettings(id);
      return;
    }
    if (command.type === "set_global_models") {
      if (failNextGlobal()) {
        failNextGlobal.set(false);
        reply({
          type: "response",
          id,
          outcome: {
            status: "failure",
            error: { code: "bad_request", message: "model is not available" },
          },
        });
        return;
      }
      stored.settings = { ...snapshot(), global: command.defaults };
      replySettings(id);
      return;
    }
    if (command.type === "set_project_models") {
      const next = snapshot();
      if (command.defaults == null) {
        delete next.project;
      } else {
        next.project = command.defaults;
      }
      stored.settings = next;
      replySettings(id);
      return;
    }
    if (command.type === "set_role_model") {
      const next = snapshot();
      const roles = next.roles.filter((row) => row.role !== command.role);
      if (command.model != null) {
        roles.push({ role: command.role, model: command.model });
      }
      next.roles = roles;
      stored.settings = next;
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
      <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border flex-none">
        <Button
          label="Global"
          size="sm"
          testID="settings-open-global"
          onPress={() => page.set("global")}
        />
        <Button
          label="Project"
          size="sm"
          testID="settings-open-project"
          onPress={() => page.set("project")}
        />
        <Button
          label="Fail next save"
          size="sm"
          testID="settings-fail-next"
          onPress={() => failNextGlobal.set(true)}
        />
        <Button
          label="Push role event"
          size="sm"
          testID="settings-push-role-event"
          onPress={() => {
            const next = snapshot();
            next.roles = [
              ...next.roles.filter((row) => row.role !== "live-role"),
              {
                role: "live-role",
                model: { provider: "claude", model: "sonnet" },
              },
            ];
            stored.settings = next;
            pushModelSettingsChanged(PROJECT.id);
          }}
        />
        <Button
          label="Seed cursor roles"
          size="sm"
          testID="settings-seed-cursor-roles"
          onPress={() => {
            const next = snapshot();
            next.roles = SAMPLE_CURSOR_AUTO_ROLES.map((row) => ({
              role: row.role,
              model: { ...row.model },
            }));
            stored.settings = next;
            pushModelSettingsChanged(PROJECT.id);
          }}
        />
        <Text testID="settings-last-command" class="text-[12px] text-muted-foreground flex-1">
          {lastCommand()}
        </Text>
      </View>
      <If when={ready() && page() === "global"}>
        <View class="flex-1 min-h-0">
          <ModelsSettingsScreen client={client} isReady={providerIsReady} />
        </View>
      </If>
      <If when={ready() && page() === "project"}>
        <View class="flex-1 min-h-0">
          <ProjectAgentsSettings
            client={client}
            project={PROJECT}
            isReady={providerIsReady}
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
