import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { SAMPLE_WORKSPACE_PROJECT, WorkspaceScreen } from "../src/features/workspace";
import type { Command, ReportDto, Task } from "../src/generated";
import { createFakeWorkspaceClient } from "./fake-workspace-client";

const TASK: Task = {
  id: "30000000-0000-4000-8000-000000000001",
  project_id: SAMPLE_WORKSPACE_PROJECT.id,
  title: "Cart API",
  spec: { description: "", steps: [], files: [], acceptance: [] },
  role: "backend",
  status: { type: "done" },
  depends_on: [],
  active_ms: 0,
};

const REPORT: ReportDto = {
  id: "40000000-0000-4000-8000-000000000001",
  project: SAMPLE_WORKSPACE_PROJECT.id,
  agent: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
  task: TASK.id,
  outcome: "completed",
  summary: "Carts merge after sign-in.",
  files_changed: [],
  learnings: [],
  created_at: 1,
};

/** A project Feed with one report, counting how often the board is read. */
function Harness() {
  const reads = signal(0);
  const { client, ready } = createFakeWorkspaceClient((command: Command) => {
    switch (command.type) {
      case "list_tasks":
        reads.set(reads() + 1);
        return { type: "tasks", tasks: [TASK] };
      case "list_feed":
        return {
          type: "feed",
          entries: [
            {
              id: "50000000-0000-4000-8000-000000000001",
              project: SAMPLE_WORKSPACE_PROJECT.id,
              at: 1,
              kind: { kind: "report", report: REPORT.id },
              text: "Report",
            },
          ],
        };
      case "list_reports":
        return { type: "reports", reports: [REPORT] };
      default:
        return null;
    }
  });
  return (
    <View class="flex-1 bg-background">
      <Text testID="board-reads">{`board reads: ${reads()}`}</Text>
      <If when={ready()}>
        <WorkspaceScreen project={SAMPLE_WORKSPACE_PROJECT} client={client} onBack={() => undefined} />
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
