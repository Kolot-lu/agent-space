import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import { sampleProject } from "../src/api/sample-project";
import {
  DiskStorageBanner,
  emptyStorageReport,
  sampleStorageReport,
  scanningStorageReport,
  type DiskBannerModel,
} from "../src/features/storage";
import { SAMPLE_STORAGE_PROJECT_ID } from "../src/features/storage/sample";
import {
  AppSettingsShell,
  ProjectSettingsShell,
} from "../src/features/settings";
import {
  createCommandsStore,
  sampleSnapshot,
} from "../src/features/commands";
import type { BuildOutput, Command, Project } from "../src/generated";
import {
  LANDING_PROJECT_ID,
  bindStorageFakeDaemon,
  type StorageFakeState,
} from "./storage-fake-daemon";

export type StorageHarnessView =
  | "normal"
  | "scanning"
  | "empty"
  | "cleaned"
  | "menu"
  | "askConfirm"
  | "typedConfirm"
  | "changeLoc"
  | "warn"
  | "paused"
  | "pausedDedicated"
  | "resources"
  | "refetch"
  | "bannerOk"
  | "bannerWarn"
  | "bannerPause"
  | "buildDefault"
  | "buildUser"
  | "buildOver"
  | "buildError";

const GB = 1024 * 1024 * 1024;
const NOW = Date.parse("2026-12-20T12:00:00Z");

/**
 * Fake-daemon Storage harness for interaction tests and screenshots.
 */
export function mountStorageView(view: StorageHarnessView): void {
  function Harness() {
    const commandLog = signal("");
    const project = sampleProject({ root: "/tmp/shop-api" });
    const state: StorageFakeState = {
      report: reportFor(view),
      project,
      getStorageCount: 0,
    };
    const socket = new FakeWebSocket({ autoOpen: true });
    const client = createDaemonClient({
      token: "test-token",
      autoReconnect: false,
      createSocket: () => socket as unknown as WebSocket,
    });
    const fake = bindStorageFakeDaemon({
      socket,
      state,
      view,
      onCommand: (command: Command) => {
        commandLog.set(`${commandLog()} ${JSON.stringify(command)}`);
      },
    });
    client.start();

    const commands = createCommandsStore();
    commands.seed({
      runs: [],
      snapshot: sampleSnapshot({ ram: 42, cpu: 18, heavy: 2, queued: 0 }),
    });

    const bannerOnly =
      view === "bannerOk" || view === "bannerWarn" || view === "bannerPause";

    return (
      <View testID="storage-harness" class="flex-1 bg-background">
        <If when={diskFor(view) != null || view === "bannerOk"}>
          <DiskStorageBanner
            disk={diskFor(view)}
            onOpenStorage={() => undefined}
          />
        </If>
        <If when={view === "resources"}>
          <AppSettingsShell
            client={client}
            commands={commands}
            section="resources"
            onSectionChange={() => undefined}
            projects={resourceProjects(project)}
          />
        </If>
        <If when={view !== "resources" && !bannerOnly}>
          <ProjectSettingsShell
            client={client}
            project={project}
            initialSection="storage"
            nowMs={() => NOW}
          />
        </If>
        <View
          testID="storage-push-changed"
          class="h-px w-px overflow-hidden"
          onPress={() => fake.pushChanged()}
        />
        <Text testID="storage-command-log" class="h-px opacity-0">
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

function reportFor(view: StorageHarnessView) {
  if (view === "scanning") {
    return scanningStorageReport();
  }
  if (view === "empty") {
    return emptyStorageReport();
  }
  if (view === "warn") {
    return sampleStorageReport({
      volume_free_bytes: 18 * GB,
      volume_total_bytes: 460 * GB,
      disk: { level: "warn", free_percent: 4, needed_bytes: 25 * GB },
    });
  }
  if (view === "paused" || view === "pausedDedicated") {
    return sampleStorageReport({
      volume_free_bytes: 8 * GB,
      volume_total_bytes: 460 * GB,
      disk: { level: "pause", free_percent: 2, needed_bytes: 15 * GB },
      last_auto_cleanup:
        view === "pausedDedicated"
          ? { at: Date.parse("2026-12-20T11:50:00Z"), freed_bytes: 4.3 * GB }
          : undefined,
    });
  }
  if (view === "buildDefault") {
    return buildReport({ budget_bytes: 92 * GB, budget_is_default: true });
  }
  if (view === "buildUser" || view === "buildError") {
    return buildReport({
      last_freed: { at: NOW - 10 * 60_000, freed_bytes: 4.3 * GB },
    });
  }
  if (view === "buildOver") {
    return buildReport({ device_bytes: 55 * GB });
  }
  return sampleStorageReport();
}

/** 30 of 40 GB used on the device, 12 GB of it by this project. */
function buildReport(overrides: Partial<BuildOutput>) {
  return sampleStorageReport({
    build_output: {
      bytes: 12 * GB,
      device_bytes: 30 * GB,
      budget_bytes: 40 * GB,
      budget_is_default: false,
      ...overrides,
    },
  });
}

function diskFor(view: StorageHarnessView): DiskBannerModel | null {
  if (view === "warn" || view === "bannerWarn") {
    return {
      level: "warn",
      freePercent: 4,
      freeBytes: 18 * GB,
      neededBytes: 25 * GB,
      projectId: SAMPLE_STORAGE_PROJECT_ID,
    };
  }
  if (view === "paused") {
    return {
      level: "pause",
      freePercent: 2,
      freeBytes: 8 * GB,
      neededBytes: 15 * GB,
      projectId: SAMPLE_STORAGE_PROJECT_ID,
    };
  }
  if (view === "pausedDedicated") {
    return {
      level: "pause",
      freePercent: 2,
      freeBytes: 8 * GB,
      neededBytes: 15 * GB,
      autoCleanedBytes: 4.3 * GB,
      projectId: SAMPLE_STORAGE_PROJECT_ID,
    };
  }
  if (view === "bannerPause") {
    return {
      level: "pause",
      freePercent: 2,
      freeBytes: 8 * GB,
      neededBytes: 15 * GB,
      projectId: SAMPLE_STORAGE_PROJECT_ID,
    };
  }
  if (view === "bannerOk") {
    return {
      level: "ok",
      freePercent: 40,
      freeBytes: 61 * GB,
      neededBytes: 0,
      projectId: SAMPLE_STORAGE_PROJECT_ID,
    };
  }
  return null;
}

function resourceProjects(shop: Project): Project[] {
  return [
    shop,
    sampleProject({
      id: LANDING_PROJECT_ID,
      name: "landing",
      root: "/tmp/landing",
    }),
  ];
}
