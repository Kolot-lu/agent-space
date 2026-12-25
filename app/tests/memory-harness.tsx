import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import { sampleProject } from "../src/api/sample-project";
import {
  MemoryScreen,
  createRecordsController,
  createSemanticSearchController,
} from "../src/features/memory";
import {
  AgentsSidebar,
  SAMPLE_AGENTS,
} from "../src/features/workspace";
import { TopBar } from "../src/shell/top-bar";
import {
  bindMemoryFakeDaemon,
  defaultMemoryFakeState,
} from "./memory-fake-daemon";
import {
  GATE_BATTERY,
  SAMPLE_NOW_MS,
  SAMPLE_DOWNLOAD_NEXT,
  sampleDownloading,
  sampleMemoryStatus,
  sampleSwitch,
} from "./memory-sample";

export type MemoryHarnessView =
  | "off"
  | "confirm"
  | "downloading"
  | "indexing"
  | "indexingFast"
  | "paused"
  | "ready"
  | "failed"
  | "progress"
  | "downloadProgress"
  | "noProject"
  | "records"
  | "noRecords";

/**
 * Fake-daemon Memory harness for interaction tests and screenshots.
 */
export function mountMemoryView(view: MemoryHarnessView): void {
  function Harness() {
    const commandLog = signal("");
    const project = sampleProject();
    const state = stateFor(view);
    const socket = new FakeWebSocket({ autoOpen: true });
    const client = createDaemonClient({
      token: "test-token",
      autoReconnect: false,
      createSocket: () => socket as unknown as WebSocket,
    });
    const fake = bindMemoryFakeDaemon({
      socket,
      state,
      onCommand: (command) => {
        commandLog.set(`${commandLog()} ${JSON.stringify(command)}`);
      },
    });
    client.start();
    const controller = createSemanticSearchController({
      getClient: () => client,
      getProjectId: () => (view === "noProject" ? null : project.id),
      nowMs: () => SAMPLE_NOW_MS,
    });
    const records = createRecordsController({
      getClient: () => client,
      getProjectId: () => (view === "noProject" ? null : project.id),
      nowMs: () => SAMPLE_NOW_MS,
    });

    return (
      <View testID="memory-harness" class="flex-1 flex-col bg-background">
        <TopBar
          screen="workspace"
          status="open"
          detail="connected"
          showBrand={false}
          devMode={false}
          project={project}
          projects={[project]}
          ramPercent={42}
          cpuPercent={18}
          pendingPermissionCount={0}
          onCommands={() => undefined}
          onGallery={() => undefined}
          onProjects={() => undefined}
          onNewProject={() => undefined}
          onSelectProject={() => undefined}
          onQuickSwitcher={() => undefined}
          onPermissions={() => undefined}
          onPanic={() => undefined}
        />
        <View class="flex-1 flex-row min-h-0">
          <AgentsSidebar
            project={project}
            agents={SAMPLE_AGENTS}
            selection={{ type: "memory" }}
            agentsExpanded
          />
          <MemoryScreen
            project={project}
            client={client}
            controller={controller}
            records={records}
          />
        </View>
        <View
          testID="memory-push-progress"
          class="h-px w-px overflow-hidden"
          onPress={() => fake.pushIndexProgress(5000, 12800)}
        />
        <View
          testID="memory-push-download"
          class="h-px w-px overflow-hidden"
          onPress={() =>
            fake.pushSwitch(
              sampleSwitch({
                enabled: true,
                embedder: sampleDownloading(SAMPLE_DOWNLOAD_NEXT),
              }),
            )
          }
        />
        <View
          testID="memory-push-changed"
          class="h-px w-px overflow-hidden"
          onPress={() => {
            state.records = [];
            state.memory = { ...state.memory, records: 0 };
            fake.pushMemoryChanged();
          }}
        />
        <Text testID="memory-command-log" class="h-px opacity-0">
          {commandLog()}
        </Text>
      </View>
    );
  }

  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}

function stateFor(view: MemoryHarnessView) {
  if (view === "off" || view === "confirm" || view === "noProject") {
    return defaultMemoryFakeState({
      memory: sampleMemoryStatus({
        embedder: { state: "disabled" },
        vectors_embedded: 0,
      }),
      snapshot: sampleSwitch({
        enabled: false,
        embedder: { state: "disabled" },
      }),
    });
  }
  if (view === "downloading" || view === "downloadProgress") {
    return defaultMemoryFakeState({
      memory: sampleMemoryStatus({
        embedder: sampleDownloading(),
        vectors_embedded: 0,
      }),
      snapshot: sampleSwitch({
        enabled: true,
        embedder: sampleDownloading(),
      }),
    });
  }
  if (view === "indexing" || view === "indexingFast" || view === "progress") {
    const base = defaultMemoryFakeState({
      memory: sampleMemoryStatus({
        vectors_embedded: 4210,
        vectors_total: 12800,
      }),
      snapshot: sampleSwitch({ enabled: true, embedder: { state: "ready" } }),
    });
    return view === "indexingFast"
      ? { ...base, resources: { ...base.resources, index_pace: "fast" as const } }
      : base;
  }
  if (view === "paused") {
    const base = defaultMemoryFakeState({
      memory: sampleMemoryStatus({
        vectors_embedded: 4210,
        vectors_total: 12800,
      }),
      snapshot: sampleSwitch({ enabled: true, embedder: { state: "ready" } }),
    });
    return {
      ...base,
      resources: { ...base.resources, background: GATE_BATTERY },
    };
  }
  if (view === "failed") {
    return defaultMemoryFakeState({
      memory: sampleMemoryStatus({
        embedder: { state: "failed", reason: "network unreachable" },
        vectors_embedded: 0,
      }),
      snapshot: sampleSwitch({
        enabled: true,
        embedder: { state: "failed", reason: "network unreachable" },
      }),
    });
  }
  if (view === "noRecords") {
    return defaultMemoryFakeState({ emptyRecords: true });
  }
  return defaultMemoryFakeState();
}
