import { View, effect, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import {
  createCommandsStore,
  sampleSnapshot,
  SAMPLE_COMMAND_AGENTS,
  SAMPLE_COMMAND_DOCS,
  SAMPLE_COMMAND_PROJECT,
} from "../src/features/commands";
import {
  MemoryAskDialog,
  MemoryWarnBanner,
  createMemoryGuardController,
  deriveGuardView,
} from "../src/features/memory-guard";
import {
  AppSettingsShell,
  type AppSettingsSection,
} from "../src/features/settings";
import {
  AgentDetail,
  AgentsSidebar,
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  sortAgents,
  type WorkspaceSelection,
} from "../src/features/workspace";
import type { CommandLimits } from "../src/generated";
import { TopBar } from "../src/shell/top-bar";
import { bindMemoryGuardFakeDaemon } from "./memory-guard-fake-daemon";
import {
  MEMORY_GUARD_LIMITS,
  memoryGuardAskRows,
} from "./memory-guard-sample";

export type MemoryGuardHarnessView = "banner" | "ask" | "resources";

const BACKEND = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";

/**
 * Seeds shell chrome for memory-guard screenshots and interaction tests.
 */
export function mountMemoryGuardView(view: MemoryGuardHarnessView): void {
  function Harness() {
    const section = signal<AppSettingsSection>(
      view === "resources" ? "resources" : "models",
    );
    const screen = signal<"workspace" | "settings">(
      view === "resources" ? "settings" : "workspace",
    );
    const selection = signal<WorkspaceSelection>({
      type: "agent",
      id: BACKEND,
    });
    const agentsExpanded = signal(true);
    const ordered = sortAgents(SAMPLE_AGENTS);
    const commands = createCommandsStore();
    const ram = view === "ask" ? 96 : view === "banner" ? 87 : 64;
    const rows = memoryGuardAskRows();
    const storedLimits = signal<CommandLimits>({ ...MEMORY_GUARD_LIMITS });
    commands.seed({
      runs: rows,
      snapshot: {
        ...sampleSnapshot({
          ram,
          cpu: 70,
          heavy: 2,
          queued: 1,
          runningHeavy: 3,
        }),
        limits: storedLimits(),
      },
    });

    let client: ReturnType<typeof createDaemonClient> | null = null;
    let daemonOpen = view !== "resources";

    if (view === "resources") {
      const socket = new FakeWebSocket({ autoOpen: true });
      client = createDaemonClient({
        token: "test-token",
        autoReconnect: false,
        createSocket: () => socket as unknown as WebSocket,
        onWelcome: () => {
          daemonOpen = true;
          if (client != null) {
            commands.bindClient(client);
          }
        },
      });
      bindMemoryGuardFakeDaemon({
        socket,
        onReady: () => undefined,
        getLimits: () => storedLimits(),
        getRuns: () => commands.runs() ?? rows,
        getRam: () => ram,
        onLimitsSaved: (limits) => {
          storedLimits.set(limits);
          commands.seed({
            runs: commands.runs() ?? rows,
            snapshot: {
              ...sampleSnapshot({ ram, cpu: 70, heavy: limits.heavy_cap }),
              limits,
            },
          });
        },
      });
      client.start();
    }

    const guard = createMemoryGuardController({
      getClient: () => (daemonOpen && client != null ? client : null),
      getProjects: () => [
        SAMPLE_COMMAND_PROJECT,
        SAMPLE_COMMAND_DOCS,
        SAMPLE_WORKSPACE_PROJECT,
      ],
      getAgents: () => SAMPLE_COMMAND_AGENTS,
      onOpenResources: () => {
        section.set("resources");
        screen.set("settings");
      },
    });

    effect(() => {
      guard.sync({
        load: commands.load(),
        limits: commands.limits(),
        runs: commands.runs(),
      });
    });

    if (view === "banner") {
      guard.seedBanner(
        deriveGuardView(commands.load(), commands.limits(), commands.runs()),
      );
    }
    if (view === "ask") {
      guard.seedAsk({
        view: deriveGuardView(
          commands.load(),
          commands.limits(),
          commands.runs(),
        ),
        rows,
        selectedIds: ["cmd-e2e"],
      });
    }

    function selectedAgent() {
      const sel = selection();
      if (sel.type !== "agent") {
        return null;
      }
      return ordered.find((agent) => agent.id === sel.id) ?? null;
    }

    return (
      <View testID="memory-guard-harness" class="flex-1 bg-background">
        <TopBar
          screen={screen() === "settings" ? "settings" : "workspace"}
          status="open"
          detail="connected"
          showBrand
          devMode={false}
          showProjects
          project={SAMPLE_WORKSPACE_PROJECT}
          projects={[SAMPLE_WORKSPACE_PROJECT]}
          ramPercent={ram}
          cpuPercent={70}
          pendingPermissionCount={0}
          showQuickSwitcher={screen() === "workspace"}
          onProviders={() => {}}
          onSettings={() => {
            section.set("models");
            screen.set("settings");
          }}
          onCommands={() => {}}
          onGallery={() => {}}
          onProjects={() => {}}
          onNewProject={() => {}}
          onSelectProject={() => {}}
          onQuickSwitcher={() => {}}
          onPermissions={() => {}}
          onPanic={() => {}}
        />
        <MemoryWarnBanner controller={guard} />
        <If when={screen() === "workspace"}>
          <View class="flex-1 flex-row min-h-0">
            <AgentsSidebar
              project={SAMPLE_WORKSPACE_PROJECT}
              agents={ordered}
              selection={selection()}
              agentsExpanded={agentsExpanded()}
              onAgentsExpandedChange={(expanded) =>
                agentsExpanded.set(expanded)
              }
              commandsStore={commands}
              pendingCount={0}
              onSelectFeed={() => selection.set({ type: "feed" })}
              onSelect={(agent) =>
                selection.set({ type: "agent", id: agent.id })
              }
              onSelectProjects={() => {}}
              onSelectCommands={() => {}}
              onSelectAppSettings={() => {
                section.set("models");
                screen.set("settings");
              }}
              onSelectProviders={() => {}}
            />
            <AgentDetail
              agent={selectedAgent()}
              commandsStore={commands}
              onSelectCommands={() => {}}
            />
          </View>
        </If>
        <If when={screen() === "settings" && client != null}>
          <AppSettingsShell
            client={client!}
            commands={commands}
            section={section()}
            onSectionChange={section.set}
          />
        </If>
        <MemoryAskDialog controller={guard} />
      </View>
    );
  }

  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}
