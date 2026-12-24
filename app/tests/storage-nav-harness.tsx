import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import { sampleProject } from "../src/api/sample-project";
import { sampleStorageReport } from "../src/features/storage";
import { SAMPLE_SETUP_STATUSES } from "../src/features/providers";
import { AppShell } from "../src/shell/app-shell";
import { createAppSession } from "../src/shell/app-session";
import type { Command } from "../src/generated";
import { bindStorageFakeDaemon, type StorageFakeState } from "./storage-fake-daemon";

const GB = 1024 * 1024 * 1024;

/**
 * App shell on a fake daemon: disk banner and Resources open project Storage.
 */
export function mountStorageNav(start: "projects" | "resources"): void {
  function Harness() {
    const project = sampleProject({ root: "/tmp/shop-api" });
    const state: StorageFakeState = {
      report: sampleStorageReport({
        disk: { level: "warn", free_percent: 4, needed_bytes: 25 * GB },
        volume_free_bytes: 18 * GB,
      }),
      project,
      getStorageCount: 0,
    };
    const socket = new FakeWebSocket({ autoOpen: true });
    const client = createDaemonClient({
      token: "test-token",
      autoReconnect: false,
      createSocket: () => socket as unknown as WebSocket,
    });
    bindStorageFakeDaemon({
      socket,
      state,
      view: "nav",
      onCommand: (_command: Command) => undefined,
    });
    client.start();

    const session = createAppSession();
    session.doctorLoading.set(false);
    session.providerSetup.seed([SAMPLE_SETUP_STATUSES.ready!]);
    session.status.set("open");
    session.clientRef.set(client);
    session.projects.set([project]);
    if (start === "resources") {
      session.openSettings("resources");
    } else {
      session.screen.set("projects");
    }
    return (
      <View testID="storage-nav-harness" class="flex-1 bg-background">
        <AppShell session={session} />
      </View>
    );
  }

  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}
