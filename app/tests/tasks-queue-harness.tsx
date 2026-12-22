import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import { SAMPLE_AGENTS, WorkspaceScreen } from "../src/features/workspace";
import { Button } from "../src/ui";
import { TopBar } from "../src/shell/top-bar";
import { bindTasksReviewFakeDaemon } from "./tasks-review-fake-daemon";
import { filterTasks } from "./tasks-filters-sample";
import {
  QUEUE_ENTRY_CHECKING,
  QUEUE_OVERLAPS,
  QUEUE_PROJECT,
  QUEUE_PROJECT_NO_CHECKS,
  emptyQueueTasks,
  failedQueue,
  populatedQueue,
  updatingQueue,
} from "./tasks-queue-sample";

export type TasksQueueHarnessView =
  | "populated"
  | "empty"
  | "no-checks"
  | "failed"
  | "live"
  | "filters";

/**
 * Real app shell seeded for merge-queue tab tests and screenshots.
 */
export function mountTasksQueueView(view: TasksQueueHarnessView): void {
  function Harness() {
    const ready = signal(false);
    const lastCmd = signal("none");
    const socket = new FakeWebSocket({ autoOpen: true });
    const client = createDaemonClient({
      token: "test-token",
      autoReconnect: false,
      createSocket: () => socket as unknown as WebSocket,
    });
    const project = view === "no-checks" ? QUEUE_PROJECT_NO_CHECKS : QUEUE_PROJECT;
    const daemon = bindTasksReviewFakeDaemon({
      socket,
      agents: SAMPLE_AGENTS,
      project,
      overlaps: view === "empty" ? [] : QUEUE_OVERLAPS,
      withPlan: view === "filters",
      onReady: () => ready.set(true),
      onCommand: (type) => lastCmd.set(type),
    });
    if (view === "empty") {
      daemon.setTasks(emptyQueueTasks());
    }
    if (view === "populated" || view === "filters") {
      daemon.setMergeQueue(populatedQueue());
    }
    if (view === "filters") {
      daemon.setTasks(filterTasks());
    }
    if (view === "failed") {
      daemon.setMergeQueue(failedQueue());
    }
    if (view === "live") {
      daemon.setMergeQueue(updatingQueue());
    }

    client.start();

    return (
      <View testID="tasks-queue-harness" class="flex-1 bg-background">
        <TopBar
          screen="workspace"
          status="open"
          detail="connected"
          showBrand
          devMode={false}
          showProjects
          project={project}
          projects={[project]}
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
              project={project}
              client={client}
              onBack={() => undefined}
            />
          </View>
        </If>
        <Text
          testID="tasks-queue-last-cmd"
          class="absolute left-0 top-0 w-px h-px opacity-0"
        >
          {lastCmd()}
        </Text>
        <Button
          label="Advance checking"
          size="sm"
          testID="tasks-queue-sim-live"
          class="absolute left-0 top-0 w-px h-px opacity-0"
          onPress={() => {
            const current = updatingQueue()[0];
            if (current == null) {
              return;
            }
            daemon.pushMergeQueueChanged({
              ...current,
              step: { type: "checking", done: 1, total: 3 },
            });
          }}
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
