import { Scroll, Text, View, type Signal } from "nsh";
import type {
  Agent,
  AgentId,
  ForgeLinkDto,
  Overlap,
  Task,
  TaskId,
} from "../../generated";
import { EmptyState, LoadingIndicator } from "../../ui";
import { onlyVisible } from "./task-filters";
import { groupTasksByStatus, type TaskColumn } from "./group-tasks";
import { pullRequestsOf } from "./forge-links";
import { TaskCard } from "./task-card";
import type { DaemonClient } from "../../api";

export type TasksBoardProps = {
  readonly tasks: readonly Task[] | null;
  readonly agents: readonly Agent[];
  readonly client: DaemonClient;
  readonly loading?: boolean;
  readonly selectedId: Signal<TaskId | null>;
  readonly overlaps: readonly Overlap[];
  /** Tasks that pass the header filters; null shows every task. */
  readonly visibleIds?: ReadonlySet<TaskId> | null;
  readonly onSelectAssignee?: (agentId: AgentId) => void;
  /** Forge links of the project; cards show their task's pull request. */
  readonly forgeLinks?: readonly ForgeLinkDto[];
};

/**
 * Kanban board. Task detail is owned by the Tasks screen.
 */
export function TasksBoard(props: TasksBoardProps) {
  const empty =
    props.tasks != null &&
    props.tasks.length === 0 &&
    props.loading !== true;
  const columns = () => {
    const shown = onlyVisible(props.tasks, props.visibleIds ?? null);
    return shown != null ? groupTasksByStatus(shown) : [];
  };

  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col">
      <If when={props.tasks == null && props.loading === true}>
        <View testID="tasks-loading" class="px-5 py-8">
          <LoadingIndicator label="Loading tasks" />
        </View>
      </If>

      <If when={empty}>
        <EmptyState
          testID="tasks-empty"
          title="No tasks yet"
          description="The coordinator creates them when you describe the work in Feed."
        />
      </If>

      <If when={props.tasks != null && props.tasks.length > 0}>
        <Scroll
          testID="tasks-board"
          class="flex-1 min-h-0 min-w-0"
          contentClass="px-5 pb-5"
          horizontal
        >
          <View class="flex-1 min-h-0 flex-row gap-2.5">
            <Each of={columns()} key={(column: TaskColumn) => column.id}>
              {(column) => (
                <View
                  testID={`tasks-column-${column().id}`}
                  accessibilityLabel={column().title}
                  class="w-[220px] flex-none rounded-(--radius) border border-border bg-surface-2 p-2 gap-2 min-h-0"
                >
                  <View class="flex-row items-center gap-1.5 px-0.5">
                    <Text class="flex-1 text-[13px] leading-[18px] font-semibold text-foreground">
                      {column().title}
                    </Text>
                    <View
                      testID={`tasks-column-${column().id}-count`}
                      class="rounded-(--radius-pill) bg-surface-3 px-1.5 h-[20px] items-center justify-center"
                    >
                      <Text class="text-[11px] font-medium text-muted-foreground">
                        {String(column().tasks.length)}
                      </Text>
                    </View>
                  </View>
                  <Scroll
                    testID={`tasks-column-${column().id}-scroll`}
                    class="flex-1 min-h-0"
                    contentClass="gap-2"
                  >
                  <Each of={column().tasks} key={(task: Task) => task.id}>
                    {(task) => (
                      <TaskCard
                        testID={`task-card-${task().id}`}
                        task={task()}
                        agents={props.agents}
                        selected={props.selectedId() === task().id}
                        onSelect={(picked) => props.selectedId.set(picked.id)}
                        onSelectAssignee={props.onSelectAssignee}
                        overlaps={props.overlaps}
                        tasks={props.tasks ?? []}
                        pr={pullRequestsOf(props.forgeLinks ?? [], task().id)[0] ?? null}
                      />
                    )}
                  </Each>
                  </Scroll>
                </View>
              )}
            </Each>
          </View>
        </Scroll>
      </If>
    </View>
  );
}
