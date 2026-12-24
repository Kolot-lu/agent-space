import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import type { Task } from "../src/generated";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";
import { TasksScreen } from "../src/features/tasks";
import { bindTasksReviewFakeDaemon } from "./tasks-review-fake-daemon";
import { INITIAL_REVIEW_TASKS } from "./tasks-review-sample";

/** More tasks than fit the window, spread over the board's columns. */
function manyTasks(): Task[] {
  const out: Task[] = [];
  for (let i = 0; i < 36; i += 1) {
    const base = INITIAL_REVIEW_TASKS[i % INITIAL_REVIEW_TASKS.length]!;
    const id = `22222222-2222-4222-8222-${String(i).padStart(12, "0")}`;
    out.push({ ...base, id, title: `Task ${i + 1}: ${base.title}` });
  }
  return out;
}

function Harness() {
  const ready = signal(false);
  const socket = new FakeWebSocket({ autoOpen: true });
  const client = createDaemonClient({
    token: "test-token",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });
  const tasks = manyTasks();
  const daemon = bindTasksReviewFakeDaemon({
    socket,
    agents: SAMPLE_AGENTS,
    withPlan: true,
    onReady: () => ready.set(true),
  });
  daemon.setTasks(tasks);
  client.start();
  return (
    <View class="flex-1 bg-background">
      <If when={ready()}>
        <TasksScreen
          project={SAMPLE_WORKSPACE_PROJECT}
          tasks={tasks}
          agents={SAMPLE_AGENTS}
          client={client}
        />
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
