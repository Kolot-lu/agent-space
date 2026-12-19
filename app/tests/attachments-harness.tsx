import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import type { Agent, AgentEvent, Command } from "../src/generated";
import {
  AgentDetail,
  AgentsSidebar,
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  sortAgents,
  type WorkspaceSelection,
} from "../src/features/workspace";
import { TopBar } from "../src/shell/top-bar";
import { Button } from "../src/ui";
import {
  FILE_ATT,
  IMAGE_ATT,
  bindAttachmentsFakeDaemon,
} from "./attachments-fake-daemon";

const TESTS_AGENT: Agent = {
  ...SAMPLE_AGENTS[3]!,
  status: { type: "paused" },
};

export type AttachmentsHarnessView =
  | "composer"
  | "error"
  | "drop"
  | "sent"
  | "lightbox";

function clockAt(hours: number, minutes: number): number {
  const date = new Date();
  date.setHours(hours, minutes, 0, 0);
  return date.getTime();
}

function timeline(agentId: string, withSent: boolean): AgentEvent[] {
  const events: AgentEvent[] = [
    { agent_id: agentId, seq: 1, at: clockAt(14, 2), kind: { type: "started" } },
    {
      agent_id: agentId,
      seq: 2,
      at: clockAt(14, 6),
      kind: {
        type: "user_message",
        text: "Please fix the checkout total and show VAT separately.",
      },
    },
    {
      agent_id: agentId,
      seq: 3,
      at: clockAt(14, 7),
      kind: {
        type: "assistant_text",
        text: "I'll inspect the checkout module and add a VAT line under the total.",
      },
    },
  ];
  if (withSent) {
    events.push({
      agent_id: agentId,
      seq: 4,
      at: clockAt(14, 8),
      kind: {
        type: "user_message",
        text: "This is what the browser shows after submit.",
        attachments: [IMAGE_ATT.id, FILE_ATT.id],
      },
    });
  }
  return events;
}

/**
 * Agent chat with attachments, real workspace chrome, and a fake daemon.
 */
export function AttachmentsHarness(props: {
  readonly view: AttachmentsHarnessView;
  readonly debug?: boolean;
}) {
  const ordered = sortAgents([
    SAMPLE_AGENTS[0]!,
    SAMPLE_AGENTS[1]!,
    SAMPLE_AGENTS[2]!,
    TESTS_AGENT,
  ]);
  const selection = signal<WorkspaceSelection>({
    type: "agent",
    id: TESTS_AGENT.id,
  });
  const ready = signal(false);
  const lastSend = signal("");
  const commands: Command[] = [];
  let pasteImage:
    | ((bytes: Uint8Array, mime: string) => Promise<void>)
    | null = null;
  const png = decodePng(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
  );
  const socket = new FakeWebSocket({ autoOpen: true });
  const client = createDaemonClient({
    token: "test-token",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });
  bindAttachmentsFakeDaemon({
    socket,
    agentId: TESTS_AGENT.id,
    events: timeline(
      TESTS_AGENT.id,
      props.view === "sent" || props.view === "lightbox",
    ),
    failUpload: props.view === "error",
    commands,
    onReady: () => ready.set(true),
  });
  client.start();

  const selected = (): Agent | null => {
    const sel = selection();
    if (sel.type !== "agent") {
      return null;
    }
    return ordered.find((a) => a.id === sel.id) ?? null;
  };

  return (
    <View testID="attachments-root" class="flex-1 bg-background relative">
      <TopBar
        screen="workspace"
        status="open"
        detail=""
        showBrand
        devMode={false}
        showProjects
        project={SAMPLE_WORKSPACE_PROJECT}
        projects={[SAMPLE_WORKSPACE_PROJECT]}
        onProviders={() => undefined}
        onSettings={() => undefined}
        onGallery={() => undefined}
        onProjects={() => undefined}
        onPanic={() => undefined}
      />
      <If when={ready()}>
        <View class="flex-1 flex-row min-h-0">
          <AgentsSidebar
            project={SAMPLE_WORKSPACE_PROJECT}
            agents={ordered}
            selection={selection()}
            onSelectFeed={() => selection.set({ type: "feed" })}
            onSelect={(agent) =>
              selection.set({ type: "agent", id: agent.id })
            }
          />
          <AgentDetail
            agent={selected()}
            client={client}
            previewDrop={
              props.view === "drop"
                ? {
                    fileCount: 2,
                    names: ["checkout-422.png", "error.log"],
                  }
                : undefined
            }
            pickFiles={async () => [
              "/Users/me/shots/checkout-422.png",
              "/Users/me/shots/error.log",
            ]}
            onSend={(_agent, text, attachments) => {
              lastSend.set(
                `${text}|${(attachments ?? []).join(",")}`,
              );
            }}
            onBindPasteImage={(paste) => {
              pasteImage = paste;
            }}
          />
        </View>
      </If>
      <If when={props.debug === true}>
        <View class="flex-row gap-2 px-3 py-1">
          <Button
            label="Paste screenshot"
            size="sm"
            testID="harness-paste-image"
            onPress={() => {
              void pasteImage?.(png, "image/png");
            }}
          />
        </View>
        <Text testID="harness-last-send" class="text-[11px] text-fg-3 px-3">
          {lastSend()}
        </Text>
      </If>
    </View>
  );
}

export function mountAttachmentsView(
  view: AttachmentsHarnessView,
  debug: boolean = false,
): void {
  mount(() => (
    <Window id="main" title={`attachments-${view}`}>
      <AttachmentsHarness view={view} debug={debug} />
    </Window>
  ));
}

function decodePng(data: string): Uint8Array {
  const binary = atob(data);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}
