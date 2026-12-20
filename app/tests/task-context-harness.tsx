import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import {
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  WorkspaceScreen,
} from "../src/features/workspace";
import { TopBar } from "../src/shell/top-bar";
import { bindTaskContextCommands } from "./task-context-fake-daemon";
import { CONTEXT_TASKS } from "./task-context-sample";
import { bindTasksReviewFakeDaemon } from "./tasks-review-fake-daemon";

export type TaskContextHarnessView = "snapshot" | "empty";

/**
 * Real app shell seeded for the Context at start tab.
 */
export function mountTaskContextView(view: TaskContextHarnessView): void {
  function Harness() {
    const ready = signal(false);
    const socket = new FakeWebSocket({ autoOpen: true });
    const client = createDaemonClient({
      token: "test-token",
      autoReconnect: false,
      createSocket: () => socket as unknown as WebSocket,
    });
    const daemon = bindTasksReviewFakeDaemon({
      socket,
      agents: SAMPLE_AGENTS,
      onReady: () => ready.set(true),
    });
    daemon.setTasks(
      view === "empty"
        ? CONTEXT_TASKS.filter((task) => task.title === "Unassigned draft")
        : CONTEXT_TASKS.filter((task) => task.title !== "Unassigned draft"),
    );
    bindTaskContextCommands(socket);
    client.start();

    return (
      <View testID="task-context-harness" class="flex-1 bg-background">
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
      </View>
    );
  }

  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}
