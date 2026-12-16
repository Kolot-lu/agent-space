import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import type {
  ClientMessage,
  CommandOutput,
  Event,
  Project,
  ServerMessage,
} from "../src/generated";
import { ProjectSettingsShell } from "../src/features/settings";
import {
  SAMPLE_MODELS,
  SAMPLE_PROVIDERS,
  sampleModelSettings,
} from "../src/features/settings/sample-models";
import { Button } from "../src/ui";

const PROJECT_ID = "11111111-1111-4111-8111-111111111111";

const BASE_PROJECT: Project = {
  id: PROJECT_ID,
  name: "shop-api",
  created_at: 1_700_000_000_000,
  root: "/tmp/shop-api",
  description: "Orders and payments",
  icon: { kind: "emoji", emoji: "🛒", color: "green" },
  isolation: "in_place",
  coordinator_can_edit_identity: true,
  repos: [],
};

/**
 * Project General settings harness with a fake daemon and injectable image pick.
 */
function Harness() {
  const socket = new FakeWebSocket({ autoOpen: true });
  const ready = signal(false);
  const lastCommand = signal("(none)");
  const commandLog = signal("");
  const failNext = signal(false);
  const project = signal<Project>({ ...BASE_PROJECT });
  const pickPath = signal<string | null>("/tmp/icon.png");
  const pickCount = signal(0);
  const stored = { project: { ...BASE_PROJECT } as Project };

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
    const encoded = JSON.stringify(command);
    // Only surface identity commands in the status strip — Agents catalog
    // traffic would otherwise churn the UI and re-enter load effects.
    if (
      command.type === "update_project" ||
      command.type === "set_project_icon_image" ||
      command.type === "set_project_coordinator_edits" ||
      command.type === "undo_project_identity"
    ) {
      lastCommand.set(encoded);
      commandLog.set(`${commandLog()} ${encoded}`);
    }
    if (failNext()) {
      failNext.set(false);
      reply({
        type: "response",
        id,
        outcome: {
          status: "failure",
          error: { code: "bad_request", message: "name is invalid" },
        },
      });
      return;
    }
    if (command.type === "update_project") {
      const next = { ...stored.project };
      if (command.name != null) {
        next.name = command.name;
      }
      if (command.description !== undefined) {
        next.description = command.description ?? undefined;
      }
      if (command.icon != null) {
        next.icon = command.icon.kind === "emoji"
          ? { kind: "emoji", emoji: command.icon.emoji, color: command.icon.color }
          : { kind: "monogram" };
      }
      stored.project = next;
      replyProject(id, next);
      pushEvent({ type: "project_saved", project: next });
      return;
    }
    if (command.type === "set_project_icon_image") {
      const next: Project = {
        ...stored.project,
        icon: { kind: "image", url: `kas-data://projects/${PROJECT_ID}/icon.png` },
      };
      stored.project = next;
      replyProject(id, next);
      pushEvent({ type: "project_saved", project: next });
      return;
    }
    if (command.type === "get_project_icon") {
      replyOk(id, {
        type: "project_icon",
        mime: "image/png",
        data_base64: "iVBORw0KGgo=",
      });
      return;
    }
    if (command.type === "set_project_coordinator_edits") {
      const next = {
        ...stored.project,
        coordinator_can_edit_identity: command.enabled,
      };
      stored.project = next;
      replyProject(id, next);
      pushEvent({ type: "project_saved", project: next });
      return;
    }
    if (command.type === "undo_project_identity") {
      const next: Project = {
        ...stored.project,
        name: "shop-api",
        description: "Orders and payments",
        icon: { kind: "emoji", emoji: "🛒", color: "green" },
      };
      stored.project = next;
      replyProject(id, next);
      pushEvent({ type: "project_saved", project: next });
      return;
    }
    if (command.type === "list_providers") {
      replyOk(id, { type: "providers", providers: [...SAMPLE_PROVIDERS] });
      return;
    }
    if (command.type === "list_models") {
      replyOk(id, {
        type: "models",
        provider: command.provider,
        models: [...(SAMPLE_MODELS[command.provider] ?? [])],
        source: "fallback",
      });
      return;
    }
    if (command.type === "get_model_settings") {
      replyOk(id, {
        type: "model_settings",
        settings: sampleModelSettings(),
      });
      return;
    }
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

  function replyProject(id: number, next: Project): void {
    replyOk(id, { type: "project", project: next });
    project.set(next);
  }

  function pushEvent(event: Event): void {
    reply({ type: "event", event });
  }

  client.start();

  return (
    <View class="flex-1 bg-background">
      <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border flex-none flex-wrap">
        <Button
          label="Fail next"
          size="sm"
          testID="general-fail-next"
          onPress={() => failNext.set(true)}
        />
        <Button
          label="Coordinator edit"
          size="sm"
          testID="general-fire-coordinator"
          onPress={() => {
            const before = stored.project;
            const next: Project = {
              ...before,
              name: "shop-api-v2",
              description: "Rewritten by coordinator",
              icon: { kind: "emoji", emoji: "🚀", color: "blue" },
            };
            stored.project = next;
            // Same order as the daemon: project_saved, then coordinator identity.
            pushEvent({ type: "project_saved", project: next });
            project.set(next);
            pushEvent({
              type: "project_identity_changed_by_coordinator",
              project: next,
            });
          }}
        />
        <Button
          label="No image"
          size="sm"
          testID="general-pick-cancel"
          onPress={() => pickPath.set(null)}
        />
        <Text testID="general-last-command" class="text-[11px] text-muted-foreground flex-1">
          {lastCommand()}
        </Text>
        <Text testID="general-command-log" class="text-[10px] text-muted-foreground">
          {commandLog()}
        </Text>
        <Text testID="general-pick-count">{`picks:${pickCount()}`}</Text>
      </View>
      <If when={ready()}>
        <View class="flex-1 min-h-0">
          <ProjectSettingsShell
            client={client}
            project={project()}
            pickImage={async () => {
              pickCount.set(pickCount() + 1);
              return pickPath();
            }}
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
