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
  name: "demo",
  created_at: 1_700_000_000_000,
  root: "/tmp/demo",
  icon: { kind: "monogram" },
  isolation: "in_place",
  coordinator_can_edit_identity: true,
  repos: [],
};

/**
 * General settings harness: monogram before a coordinator identity edit.
 */
function Harness() {
  const socket = new FakeWebSocket({ autoOpen: true });
  const ready = signal(false);
  const project = signal<Project>({ ...BASE_PROJECT });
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
    if (command.type === "undo_project_identity") {
      stored.project = { ...BASE_PROJECT };
      replyOk(id, { type: "project", project: stored.project });
      project.set(stored.project);
      pushEvent({ type: "project_saved", project: stored.project });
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

  function pushEvent(event: Event): void {
    reply({ type: "event", event });
  }

  client.start();

  return (
    <View class="flex-1 bg-background">
      <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border flex-none">
        <Button
          label="Coordinator edit"
          size="sm"
          testID="live-fire-coordinator"
          onPress={() => {
            const next: Project = {
              ...stored.project,
              description: "Orders and payments API",
              icon: { kind: "emoji", emoji: "🚀", color: "blue" },
            };
            stored.project = next;
            pushEvent({ type: "project_saved", project: next });
            project.set(next);
            pushEvent({
              type: "project_identity_changed_by_coordinator",
              project: next,
            });
          }}
        />
        <Text testID="live-project-icon-kind" class="text-[11px] text-muted-foreground">
          {project().icon.kind}
        </Text>
      </View>
      <If when={ready()}>
        <View class="flex-1 min-h-0">
          <ProjectSettingsShell client={client} project={project()} />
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
