import { Text, View, mount, signal, untracked } from "nsh";
import { Window } from "nsh/desktop";
import type { Command, Task } from "../src/generated";
import { TaskDetail } from "../src/features/tasks/task-detail";
import { SAMPLE_AGENTS } from "../src/features/workspace";
import { Button } from "../src/ui";
import { createFakeWorkspaceClient } from "./fake-workspace-client";

const BACKEND = SAMPLE_AGENTS.find((agent) => agent.name === "backend")!;
const AT = Date.UTC(2026, 0, 15, 12, 30);

const SAMPLE: Task = {
  id: "33333333-3333-4333-8333-333333333301",
  project_id: BACKEND.project_id,
  title: "Orders API",
  spec: { description: "List the orders of a shop.", steps: [], files: [], acceptance: [] },
  role: "backend",
  status: { type: "in_progress" },
  assignee: BACKEND.id,
  depends_on: [],
  active_ms: 0,
};

/**
 * One task's detail over a fake daemon. Answers change the task as the daemon's
 * `task_saved` would; buttons put it into the states that only agents reach.
 */
export function mountTaskManage(initial: Partial<Task> = {}): void {
  function Harness() {
    const task = signal<Task>({ ...SAMPLE, ...initial });
    const sent = signal<readonly string[]>([]);
    const refuse = signal(false);
    const change = (next: Partial<Task>) => task.set({ ...untracked(task), ...next });

    const fake = createFakeWorkspaceClient((command: Command) => {
      if (
        command.type !== "edit_task" &&
        command.type !== "cancel_task" &&
        command.type !== "reopen_task"
      ) {
        return null;
      }
      const { task: _, ...rest } = command;
      sent.set([...sent(), JSON.stringify(rest)]);
      if (refuse()) {
        return { failure: "this client may only view" };
      }
      const current = task();
      if (command.type === "edit_task") {
        change({
          title: command.title ?? current.title,
          spec: { ...current.spec, description: command.description ?? current.spec.description },
          text_changed_after_hand_in: current.status.type === "review",
          edits: [
            ...(current.edits ?? []),
            {
              at: AT,
              by: { type: "user" },
              old_title: command.title != null ? current.title : undefined,
              old_description: command.description != null ? current.spec.description : undefined,
            },
          ],
        });
      } else if (command.type === "cancel_task") {
        change({
          status: { type: "cancelled" },
          cancellation: { at: AT, by: { type: "user" }, reason: command.reason },
        });
      } else {
        change({ status: { type: "todo" }, cancellation: undefined, assignee: undefined });
      }
      return { type: "task", task: task() };
    });

    return (
      <View testID="task-manage" class="flex-1 bg-background">
        <View class="flex-row gap-2 p-1 flex-none">
          <Button testID="task-manage-refuse" label="Refuse" onPress={() => refuse.set(true)} />
          <Button
            testID="task-manage-done"
            label="Done"
            onPress={() => change({ status: { type: "done" } })}
          />
        </View>
        <Text testID="task-manage-sent" class="text-[11px] text-fg-3 flex-none">
          {`sent:${sent().join(";")}`}
        </Text>
        <If when={fake.ready()}>
          <View class="flex-1 w-[420px]">
            <TaskDetail
              task={task()}
              client={fake.client}
              agents={SAMPLE_AGENTS}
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
}
