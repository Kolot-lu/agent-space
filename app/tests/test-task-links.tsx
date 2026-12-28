import { Text, View, mount, signal, untracked } from "nsh";
import { Window } from "nsh/desktop";
import type { Command, Task, TaskId, TaskLinkKind } from "../src/generated";
import { TaskDetail } from "../src/features/tasks/task-detail";
import { SAMPLE_AGENTS } from "../src/features/workspace";
import { Button } from "../src/ui";
import { createFakeWorkspaceClient } from "./fake-workspace-client";

const PROJECT = SAMPLE_AGENTS[0]!.project_id;
const AT = Date.UTC(2026, 0, 15, 12, 30);

function sample(id: string, title: string, extra: Partial<Task> = {}): Task {
  return {
    id,
    project_id: PROJECT,
    title,
    spec: { description: `About ${title}.`, steps: [], files: [], acceptance: [] },
    role: "backend",
    status: { type: "todo" },
    depends_on: [],
    active_ms: 0,
    ...extra,
  };
}

const TASKS: readonly Task[] = [
  sample("aaaaaaaa-0000-4000-8000-000000000001", "Orders API", {
    decisions: [{ at: AT, by: { type: "user" }, text: "Page by id, not by offset." }],
  }),
  sample("bbbbbbbb-0000-4000-8000-000000000002", "Orders schema"),
  sample("cccccccc-0000-4000-8000-000000000003", "Checkout UI"),
  sample("dddddddd-0000-4000-8000-000000000004", "Old import", { status: { type: "done" } }),
];

/** Task details over a fake daemon that keeps decisions and links as the daemon does. */
function Harness() {
  const tasks = signal<readonly Task[]>(TASKS);
  const selected = signal<TaskId>(TASKS[0]!.id);
  const sent = signal<readonly string[]>([]);
  const refuse = signal(false);
  const current = () => tasks().find((task) => task.id === selected())!;
  const find = (id: TaskId) => untracked(tasks).find((task) => task.id === id)!;
  const save = (next: Task) =>
    tasks.set(untracked(tasks).map((task) => (task.id === next.id ? next : task)));

  function link(task: Task, other: TaskId, kind: TaskLinkKind, remove: boolean): void {
    if (kind === "needs") {
      const rest = task.depends_on.filter((id) => id !== other);
      save({ ...task, depends_on: remove ? rest : [...rest, other] });
      return;
    }
    const without = (from: Task, id: TaskId) =>
      (from.links ?? []).filter((entry) => !(entry.kind === kind && entry.task === id));
    if (!remove) {
      save({ ...task, links: [...without(task, other), { kind, task: other }] });
      return;
    }
    const partner = find(other);
    const stored = (task.links ?? []).length !== without(task, other).length;
    if (stored) {
      save({ ...task, links: without(task, other) });
    } else if (kind === "with") {
      save({ ...partner, links: without(partner, task.id) });
    }
  }

  const fake = createFakeWorkspaceClient((command: Command) => {
    if (
      command.type !== "add_task_decision" &&
      command.type !== "remove_task_decision" &&
      command.type !== "link_tasks"
    ) {
      return null;
    }
    const { type, ...rest } = command;
    sent.set([...sent(), `${type}:${Object.values(rest).slice(1).join(",")}`]);
    if (refuse()) {
      return { failure: "this would close a circle of needs" };
    }
    const task = find(command.task);
    if (command.type === "add_task_decision") {
      save({
        ...task,
        decisions: [...(task.decisions ?? []), { at: AT + 1, by: { type: "user" }, text: command.text }],
      });
    } else if (command.type === "remove_task_decision") {
      const removed = task.decisions![command.number - 1]!;
      save({
        ...task,
        decisions: task.decisions!.filter((_, index) => index !== command.number - 1),
        edits: [...(task.edits ?? []), { at: AT, by: { type: "user" }, removed_decision: removed.text }],
      });
    } else {
      link(task, command.other, command.kind, command.remove);
    }
    return { type: "task", task: find(command.task) };
  });

  return (
    <View testID="task-links-harness" class="flex-1 bg-background">
      <View class="flex-row gap-2 p-1 flex-none">
        <Button testID="harness-refuse" label="Refuse" onPress={() => refuse.set(true)} />
        <Button testID="harness-open-schema" label="Schema" onPress={() => selected.set(TASKS[1]!.id)} />
        <Button testID="harness-open-done" label="Done task" onPress={() => selected.set(TASKS[3]!.id)} />
      </View>
      <Text testID="harness-sent" class="text-[11px] text-fg-3 flex-none">
        {`sent:${sent().join(";")}`}
      </Text>
      <If when={fake.ready()}>
        <View class="flex-1 w-[420px]">
          <TaskDetail
            task={current()}
            client={fake.client}
            agents={SAMPLE_AGENTS}
            tasks={tasks()}
            onSelectTask={(id) => selected.set(id)}
            onClose={() => undefined}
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
