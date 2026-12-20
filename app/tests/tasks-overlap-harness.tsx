import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import {
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  WorkspaceScreen,
} from "../src/features/workspace";
import { Button } from "../src/ui";
import { TopBar } from "../src/shell/top-bar";
import { bindTasksOverlapFakeDaemon } from "./tasks-overlap-fake-daemon";
import {
  OVERLAP_CHECKOUT,
  PAIR_OVERLAPS,
  PAIR_TASKS,
  TWO_PARTNER_OVERLAPS,
  TWO_PARTNER_TASKS,
} from "./tasks-overlap-sample";

export type TasksOverlapHarnessView = "pair" | "two";

/**
 * Real app shell seeded for overlap chip tests and screenshots.
 */
export function mountTasksOverlapView(view: TasksOverlapHarnessView): void {
  function Harness() {
    const ready = signal(false);
    const socket = new FakeWebSocket({ autoOpen: true });
    const client = createDaemonClient({
      token: "test-token",
      autoReconnect: false,
      createSocket: () => socket as unknown as WebSocket,
    });
    const daemon = bindTasksOverlapFakeDaemon({
      socket,
      agents: SAMPLE_AGENTS,
      initialTasks: view === "two" ? TWO_PARTNER_TASKS : PAIR_TASKS,
      initialOverlaps: view === "two" ? TWO_PARTNER_OVERLAPS : PAIR_OVERLAPS,
      onReady: () => ready.set(true),
    });

    client.start();

    return (
      <View testID="tasks-overlap-harness" class="flex-1 bg-background">
        <TopBar
          screen="workspace"
          status="open"
          detail="connected"
          showBrand
          devMode={false}
          showProjects
          project={SAMPLE_WORKSPACE_PROJECT}
          projects={[SAMPLE_WORKSPACE_PROJECT]}
          ramPercent={42}
          cpuPercent={28}
          pendingPermissionCount={0}
          showQuickSwitcher
          onProviders={() => undefined}
          onSettings={() => undefined}
          onCommands={() => undefined}
          onGallery={() => undefined}
          onProjects={() => undefined}
          onNewProject={() => undefined}
          onSelectProject={() => undefined}
          onQuickSwitcher={() => undefined}
          onPermissions={() => undefined}
          onPanic={() => undefined}
        />
        <If when={ready()}>
          <View class="flex-1 min-h-0">
            <WorkspaceScreen
              project={SAMPLE_WORKSPACE_PROJECT}
              client={client}
              onBack={() => undefined}
            />
          </View>
        </If>
        <Button
          label="Clear overlaps"
          size="sm"
          testID="tasks-overlap-sim-clear"
          class="absolute left-0 top-0 w-px h-px opacity-0"
          onPress={() => {
            daemon.setOverlaps([]);
            daemon.pushOverlapsChanged();
          }}
        />
        <Button
          label="Move checkout to done"
          size="sm"
          testID="tasks-overlap-sim-done"
          class="absolute left-[240px] top-0 w-px h-px opacity-0"
          onPress={() => {
            const current = daemon
              .tasks()
              .find((task) => task.id === OVERLAP_CHECKOUT);
            if (current == null) {
              return;
            }
            daemon.setOverlaps([]);
            daemon.pushTaskSaved({ ...current, status: { type: "done" } });
          }}
        />
        <Text
          testID="tasks-overlap-ready"
          class="absolute left-[480px] top-0 w-px h-px opacity-0"
        >
          {ready() ? "ready" : "connecting"}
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
