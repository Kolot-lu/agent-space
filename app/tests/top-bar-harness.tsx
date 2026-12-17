import { View, cleanup, keymap, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { DaemonClient } from "../src/api";
import {
  createCommandsStore,
  sampleRun,
  sampleSnapshot,
} from "../src/features/commands";
import {
  PanicDialog,
  PanicResultBanner,
  createPanicController,
  type PanicPreviewView,
  type PanicResultView,
} from "../src/features/panic";
import {
  ProjectsScreen,
  SAMPLE_IMAGE_DATA_BY_ID,
  SAMPLE_PROJECTS,
} from "../src/features/projects";
import {
  AgentDetail,
  AgentsSidebar,
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  sortAgents,
  type WorkspaceSelection,
} from "../src/features/workspace";
import { TopBar } from "../src/shell/top-bar";
import type { AppScreen } from "../src/shell/app-session";
import type { Agent } from "../src/generated";

export type TopBarHarnessView =
  | "projects"
  | "workspace"
  | "workspace-warn"
  | "switcher"
  | "panic"
  | "panic-empty"
  | "result";

type Seed = {
  readonly screen: AppScreen;
  readonly project: typeof SAMPLE_WORKSPACE_PROJECT | null;
  readonly ram: number | null;
  readonly cpu: number | null;
  readonly pending: number;
  readonly switcherOpen: boolean;
  readonly panicPreview: PanicPreviewView | null;
  readonly panicOpen: boolean;
  readonly panicResult: PanicResultView | null;
};

const BACKEND = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";

export const PREVIEW_BUSY: PanicPreviewView = {
  runningCommands: 3,
  queuedCommands: 2,
  agentCount: 5,
  projectNames: ["shop-api", "landing"],
};

export const PREVIEW_EMPTY: PanicPreviewView = {
  runningCommands: 0,
  queuedCommands: 0,
  agentCount: 0,
  projectNames: [],
};

export const RESULT_SAMPLE: PanicResultView = {
  killedCommands: 3,
  cancelledCommands: 2,
  pausedAgents: 3,
  failures: [],
};

const SEEDS: Record<TopBarHarnessView, Seed> = {
  projects: {
    screen: "projects",
    project: null,
    ram: 64,
    cpu: 42,
    pending: 0,
    switcherOpen: false,
    panicPreview: null,
    panicOpen: false,
    panicResult: null,
  },
  workspace: {
    screen: "workspace",
    project: SAMPLE_WORKSPACE_PROJECT,
    ram: 64,
    cpu: 42,
    pending: 0,
    switcherOpen: false,
    panicPreview: PREVIEW_EMPTY,
    panicOpen: false,
    panicResult: null,
  },
  "workspace-warn": {
    screen: "workspace",
    project: SAMPLE_WORKSPACE_PROJECT,
    ram: 88,
    cpu: 64,
    pending: 3,
    switcherOpen: false,
    panicPreview: null,
    panicOpen: false,
    panicResult: null,
  },
  switcher: {
    screen: "workspace",
    project: SAMPLE_WORKSPACE_PROJECT,
    ram: 81,
    cpu: 64,
    pending: 0,
    switcherOpen: true,
    panicPreview: null,
    panicOpen: false,
    panicResult: null,
  },
  panic: {
    screen: "workspace",
    project: SAMPLE_WORKSPACE_PROJECT,
    ram: 81,
    cpu: 64,
    pending: 0,
    switcherOpen: false,
    panicPreview: PREVIEW_BUSY,
    panicOpen: true,
    panicResult: null,
  },
  "panic-empty": {
    screen: "workspace",
    project: SAMPLE_WORKSPACE_PROJECT,
    ram: null,
    cpu: null,
    pending: 0,
    switcherOpen: false,
    panicPreview: PREVIEW_EMPTY,
    panicOpen: true,
    panicResult: null,
  },
  result: {
    screen: "workspace",
    project: SAMPLE_WORKSPACE_PROJECT,
    ram: 64,
    cpu: 42,
    pending: 0,
    switcherOpen: false,
    panicPreview: null,
    panicOpen: false,
    panicResult: RESULT_SAMPLE,
  },
};

export type TopBarHarnessOptions = {
  readonly getClient?: () => DaemonClient | null;
};

/**
 * Top bar over real shell chrome (projects list or workspace sidebar + detail).
 */
export function mountTopBarView(
  view: TopBarHarnessView,
  options: TopBarHarnessOptions = {},
): void {
  const seed = SEEDS[view];
  function Harness() {
    const switcherOpen = signal(seed.switcherOpen);
    const ordered = sortAgents(SAMPLE_AGENTS);
    const selection = signal<WorkspaceSelection>({
      type: "agent",
      id: BACKEND,
    });
    const agentsExpanded = signal(true);
    const commands = createCommandsStore();
    commands.seed({
      runs: [
        sampleRun({
          id: "cmd-run",
          agent: BACKEND,
          argv: ["cargo", "test", "-p", "orders"],
          class: "test",
          status: { type: "running", pid: 4122 },
          progress: {
            type: "tests",
            passed: 12,
            failed: 0,
            skipped: 0,
            total: 40,
          },
          queuedAgo: 200_000,
          startedAgo: 190_000,
        }),
      ],
      snapshot: sampleSnapshot({
        ram: seed.ram ?? 64,
        cpu: seed.cpu ?? 42,
        heavy: 2,
        queued: 1,
      }),
    });

    const panic = createPanicController({
      getClient: () => options.getClient?.() ?? null,
      getProjects: () => SAMPLE_PROJECTS,
    });
    if (seed.panicOpen && seed.panicPreview != null) {
      panic.seedPreview(seed.panicPreview);
    }
    if (seed.panicResult != null) {
      panic.seedResult(seed.panicResult);
    }

    function openPanic(): void {
      if (options.getClient != null) {
        void panic.openDialog();
        return;
      }
      panic.seedPreview(seed.panicPreview ?? PREVIEW_EMPTY);
    }

    const unbind = keymap.bind(
      { "mod+shift+escape": () => openPanic() },
      { when: "always" },
    );
    cleanup(unbind);

    function selected(): Agent | null {
      const sel = selection();
      if (sel.type !== "agent") {
        return null;
      }
      return ordered.find((agent) => agent.id === sel.id) ?? null;
    }

    return (
      <View testID="top-bar-harness" class="flex-1 bg-background">
        <TopBar
          screen={seed.screen}
          status="open"
          detail="connected"
          showBrand
          devMode={false}
          showProjects
          project={seed.project}
          projects={[...SAMPLE_PROJECTS]}
          ramPercent={seed.ram}
          cpuPercent={seed.cpu}
          pendingPermissionCount={seed.pending}
          showQuickSwitcher={seed.screen === "workspace"}
          projectSwitcherOpen={switcherOpen()}
          onProjectSwitcherOpenChange={(open) => switcherOpen.set(open)}
          onProviders={() => {}}
          onSettings={() => {}}
          onCommands={() => {}}
          onGallery={() => {}}
          onProjects={() => {}}
          onNewProject={() => {}}
          onSelectProject={() => {}}
          onQuickSwitcher={() => {}}
          onPermissions={() => {}}
          onPanic={openPanic}
        />
        <If when={panic.result() != null}>
          <PanicResultBanner
            result={panic.result()!}
            onDismiss={panic.dismissResult}
          />
        </If>
        <If when={seed.screen === "projects"}>
          <ProjectsScreen
            projects={[...SAMPLE_PROJECTS]}
            error={null}
            loading={false}
            currentProjectId={null}
            onRefresh={() => {}}
            onOpen={() => {}}
            client={null}
            imageDataById={SAMPLE_IMAGE_DATA_BY_ID}
          />
        </If>
        <If when={seed.screen === "workspace"}>
          <View testID="top-bar-workspace-body" class="flex-1 flex-row min-h-0">
            <AgentsSidebar
              project={SAMPLE_WORKSPACE_PROJECT}
              agents={ordered}
              selection={selection()}
              agentsExpanded={agentsExpanded()}
              onAgentsExpandedChange={(expanded) => agentsExpanded.set(expanded)}
              commandsStore={commands}
              pendingCount={seed.pending}
              onSelectFeed={() => selection.set({ type: "feed" })}
              onSelect={(agent) =>
                selection.set({ type: "agent", id: agent.id })
              }
              onSelectProjects={() => {}}
              onSelectCommands={() => {}}
              onSelectAppSettings={() => {}}
              onSelectProviders={() => {}}
            />
            <AgentDetail
              agent={selected()}
              commandsStore={commands}
              onSelectCommands={() => {}}
            />
          </View>
        </If>
        <PanicDialog
          open={panic.open()}
          preview={panic.preview()}
          busy={panic.busy()}
          error={panic.error()}
          onClose={panic.close}
          onConfirm={() => void panic.confirm()}
        />
      </View>
    );
  }
  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}
