import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";
import { TasksScreen } from "../src/features/tasks";
import { Button } from "../src/ui";
import { filterTasks } from "./tasks-filters-sample";
import { bindTasksReviewFakeDaemon } from "./tasks-review-fake-daemon";

/**
 * Tasks screen on its own with a hidden button that switches the project.
 */
export function mountTasksFiltersSwitch(): void {
  function Harness() {
    const ready = signal(false);
    const project = signal(SAMPLE_WORKSPACE_PROJECT);
    const socket = new FakeWebSocket({ autoOpen: true });
    const client = createDaemonClient({
      token: "test-token",
      autoReconnect: false,
      createSocket: () => socket as unknown as WebSocket,
    });
    const daemon = bindTasksReviewFakeDaemon({
      socket,
      agents: SAMPLE_AGENTS,
      withPlan: true,
      onReady: () => ready.set(true),
    });
    const tasks = filterTasks();
    daemon.setTasks(tasks);
    client.start();
    return (
      <View class="flex-1 bg-background">
        <If when={ready()}>
          <TasksScreen
            project={project()}
            tasks={tasks}
            agents={SAMPLE_AGENTS}
            client={client}
          />
        </If>
        <Button
          label="Switch project"
          size="sm"
          testID="tasks-filters-switch"
          class="absolute left-0 top-0 w-px h-px opacity-0"
          onPress={() =>
            project.set({
              ...SAMPLE_WORKSPACE_PROJECT,
              id: "11111111-1111-4111-8111-111111111222",
            })
          }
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
