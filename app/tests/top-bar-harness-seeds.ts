import type {
  PanicPreviewView,
  PanicResultView,
} from "../src/features/panic";
import { SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";
import type { AppScreen } from "../src/shell/app-session";

export type TopBarHarnessView =
  | "projects"
  | "workspace"
  | "workspace-warn"
  | "switcher"
  | "panic"
  | "panic-empty"
  | "result";

export type TopBarHarnessSeed = {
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

export const TOP_BAR_SEEDS: Record<TopBarHarnessView, TopBarHarnessSeed> = {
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
