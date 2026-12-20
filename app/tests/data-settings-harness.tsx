import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import {
  createCommandsStore,
  sampleSnapshot,
} from "../src/features/commands";
import {
  AppSettingsShell,
  createDataSettingsController,
  type AppSettingsSection,
} from "../src/features/settings";
import { SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";
import type {
  BackupList,
  ClientMessage,
  ServerMessage,
} from "../src/generated";
import { TopBar } from "../src/shell/top-bar";
import { sampleBackupList } from "./data-settings-sample";
import {
  sampleDownloading,
  sampleMemoryStatus,
  sampleSwitch,
} from "./memory-sample";
import { defaultResourceView } from "./resources-default-view";

export type DataSettingsHarnessView =
  | "default"
  | "confirm"
  | "blocked"
  | "restarting"
  | "empty"
  | "error"
  | "backedUp"
  | "semOff"
  | "semDownloading"
  | "semNoProject";

/**
 * Real app shell chrome seeded for Settings › Data tests and screenshots.
 */
export function mountDataSettingsView(view: DataSettingsHarnessView): void {
  function Harness() {
    const section = signal<AppSettingsSection>("data");
    const commands = createCommandsStore();
    commands.seed({
      runs: [],
      snapshot: sampleSnapshot({ ram: 42, cpu: 18, heavy: 0, queued: 0 }),
    });

    const listSeed =
      view === "empty" ? sampleBackupList({ items: [] }) : sampleBackupList();
    const stored = signal<BackupList>(listSeed);

    const socket = new FakeWebSocket({ autoOpen: true });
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
        return;
      }
      if (message.type !== "request") {
        return;
      }
      const { id, command } = message;
      if (command.type === "list_backups") {
        replyOk(id, { type: "backup_list", list: stored() });
        return;
      }
      if (command.type === "create_backup") {
        const created = {
          name: "kas-20261218-132500-manual-v9.db",
          reason: "manual" as const,
          created_at: Math.floor(Date.parse("2026-12-18T13:25:00") / 1000),
          size_bytes: 48 * 1024 * 1024,
          schema_version: 9,
          compatible: true,
        };
        stored.set({
          ...stored(),
          items: [created, ...stored().items],
        });
        replyOk(id, { type: "backup_info", backup: created });
        return;
      }
      if (command.type === "restore_backup") {
        if (view === "blocked") {
          reply({
            type: "response",
            id,
            outcome: {
              status: "failure",
              error: {
                code: "bad_request",
                message:
                  "2 agents are working. Pause or stop them before restoring.",
              },
            },
          });
          return;
        }
        replyOk(id, {
          type: "restore_outcome",
          outcome: { restart_required: true },
        });
        return;
      }
      if (command.type === "set_backup_keep_daily") {
        stored.set({ ...stored(), keep_daily: command.keep });
        replyOk(id, { type: "backup_keep_daily", keep: command.keep });
        return;
      }
      const downloading = view === "semDownloading";
      const off = view === "semOff" || view === "semNoProject" || view === "default" || view === "confirm" || view === "blocked" || view === "restarting" || view === "empty" || view === "error" || view === "backedUp";
      if (command.type === "memory_status") {
        replyOk(id, {
          type: "memory_status",
          status: sampleMemoryStatus({
            embedder: downloading
              ? sampleDownloading()
              : off
                ? { state: "disabled" }
                : { state: "ready" },
          }),
        });
        return;
      }
      if (command.type === "get_semantic_search") {
        replyOk(id, {
          type: "semantic_search",
          status: sampleSwitch({
            enabled: downloading,
            embedder: downloading
              ? sampleDownloading()
              : { state: "disabled" },
          }),
        });
        return;
      }
      if (command.type === "set_semantic_search") {
        replyOk(id, {
          type: "semantic_search",
          status: sampleSwitch({
            enabled: command.enabled,
            embedder: command.enabled
              ? { state: "not_downloaded" }
              : { state: "disabled" },
          }),
        });
        return;
      }
      if (command.type === "get_resources") {
        replyOk(id, { type: "resources", view: defaultResourceView() });
      }
    }

    function reply(message: ServerMessage): void {
      socket.simulateMessage(JSON.stringify(message));
    }

    function replyOk(id: number, output: object): void {
      reply({
        type: "response",
        id,
        outcome: { status: "success", output: output as never },
      });
    }

    client.start();

    const controller = createDataSettingsController({
      getClient: () => client,
      reconnectDaemon: async () => undefined,
      nowMs: () => Date.parse("2026-12-18T15:00:00"),
    });
    if (view === "error") {
      controller.seedPhase({
        loadError: "Backup failed: not enough disk space (needs 48 MB).",
      });
    } else if (view === "backedUp") {
      const name = "kas-20261218-132500-manual-v9.db";
      controller.seed(
        sampleBackupList({
          items: [
            {
              name,
              reason: "manual",
              created_at: Math.floor(Date.parse("2026-12-18T13:25:00") / 1000),
              size_bytes: 48 * 1024 * 1024,
              schema_version: 9,
              compatible: true,
            },
            ...sampleBackupList().items,
          ],
        }),
      );
      controller.seedPhase({ highlightedName: name });
    } else {
      controller.seed(stored());
    }

    const restoreTarget =
      stored().items.find((item) => item.name.includes("20261217"))?.name ??
      stored().items[0]?.name;
    if (view === "confirm" && restoreTarget != null) {
      controller.seedPhase({ confirmName: restoreTarget });
    }
    if (view === "blocked" && restoreTarget != null) {
      controller.seedPhase({
        blocked: {
          name: restoreTarget,
          message: "2 agents are working. Pause or stop them before restoring.",
        },
      });
    }
    if (view === "restarting") {
      controller.seedPhase({
        restarting: true,
        restoringLabel: "Dec 17 09:00",
      });
    }

    return (
      <View testID="data-settings-harness" class="flex-1 bg-background">
        <TopBar
          screen="settings"
          status="open"
          detail="connected"
          showBrand
          devMode={false}
          showProjects
          project={SAMPLE_WORKSPACE_PROJECT}
          projects={[SAMPLE_WORKSPACE_PROJECT]}
          ramPercent={42}
          cpuPercent={18}
          pendingPermissionCount={0}
          onProviders={() => {}}
          onSettings={() => {}}
          onCommands={() => {}}
          onGallery={() => {}}
          onProjects={() => {}}
          onNewProject={() => {}}
          onSelectProject={() => {}}
          onQuickSwitcher={() => {}}
          onPermissions={() => {}}
          onPanic={() => {}}
        />
        <AppSettingsShell
          client={client}
          commands={commands}
          section={section()}
          onSectionChange={section.set}
          reconnectDaemon={async () => undefined}
          dataController={controller}
          currentProject={
            view === "semNoProject" ? null : SAMPLE_WORKSPACE_PROJECT
          }
          onOpenProjectMemory={() => undefined}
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
