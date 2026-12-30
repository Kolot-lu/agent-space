import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import type { Agent, Task } from "../src/generated";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";
import { TasksScreen } from "../src/features/tasks";
import { bindTasksReviewFakeDaemon } from "./tasks-review-fake-daemon";
import { INITIAL_REVIEW_TASKS } from "./tasks-review-sample";

const LONG_REPORT = [
  "Added the order export: CSV and JSON from the orders page.",
  "",
  "## What changed",
  "- New export service with streaming rows so large shops do not run out of memory.",
  "- The orders page has an Export button with a format menu.",
  "- Tests cover empty, small and very large exports and the error path.",
  "",
  "## How to check",
  "Open Orders, press Export, choose CSV and compare the file with the table.",
].join("\n");

export const REMOVED_AGENT: Agent = {
  ...SAMPLE_AGENTS[2]!,
  id: "99999999-9999-4999-8999-999999999999",
  name: "old-backend",
  removed_at: 1_700_000_000_000,
};

/** Review and Done with long hand-in reports, 25 done tasks, one cancelled, mixed assignees. */
export function longReportTasks(): Task[] {
  const base = INITIAL_REVIEW_TASKS[0]!;
  const make = (n: number, status: Task["status"], assignee?: Agent["id"]): Task => ({
    ...base,
    id: `33333333-3333-4333-8333-${String(n).padStart(12, "0")}`,
    title: `Task ${n}: order export`,
    status,
    assignee,
    summary: LONG_REPORT,
  });
  const out: Task[] = [];
  for (let n = 1; n <= 25; n += 1) {
    out.push(make(n, { type: "done" }, n % 2 === 0 ? SAMPLE_AGENTS[2]!.id : REMOVED_AGENT.id));
  }
  out.push(make(26, { type: "review" }, SAMPLE_AGENTS[0]!.id));
  out.push(make(27, { type: "todo" }));
  out.push({ ...make(28, { type: "cancelled" }, SAMPLE_AGENTS[3]!.id), title: "Task 28: dropped idea" });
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
  const tasks = longReportTasks();
  const daemon = bindTasksReviewFakeDaemon({
    socket,
    agents: [...SAMPLE_AGENTS, REMOVED_AGENT],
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
          agents={[...SAMPLE_AGENTS, REMOVED_AGENT]}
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
