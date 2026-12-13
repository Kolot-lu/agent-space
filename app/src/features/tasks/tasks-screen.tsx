import { Scroll, Text, View } from "nsh";
import type { Agent, AgentId, Task } from "../../generated";
import { EmptyState } from "../../ui";
import { groupTasksByStatus, type TaskColumn } from "./group-tasks";
import { TaskCard } from "./task-card";

export type TasksScreenProps = {
  readonly tasks: readonly Task[] | null;
  readonly agents: readonly Agent[];
  readonly loading?: boolean;
  readonly onSelectAssignee?: (agentId: AgentId) => void;
};

/**
 * Kanban board: columns by status, live task cards.
 */
export function TasksScreen(props: TasksScreenProps) {
  const empty =
    props.tasks != null &&
    props.tasks.length === 0 &&
    props.loading !== true;
  const columns = () =>
    props.tasks != null ? groupTasksByStatus(props.tasks) : [];

  return (
    <View testID="tasks-screen" class="flex-1 min-w-0 flex-col bg-background">
      <View class="px-5 pt-[18px] pb-3 flex-none">
        <Text class="text-[20px] leading-[26px] font-semibold text-foreground">
          Tasks
        </Text>
      </View>

      <If when={props.tasks == null && props.loading === true}>
        <EmptyState
          testID="tasks-loading"
          title="Loading tasks"
          description="Asking the daemon for this project's plan."
        />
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
          class="flex-1 min-h-0"
          contentClass="px-5 pb-5"
          horizontal
        >
          <View class="flex-row gap-2.5 items-start min-h-[560px]">
            <Each of={columns()} key={(c: TaskColumn) => c.id}>
              {(column) => (
                <View
                  testID={`tasks-column-${column().id}`}
                  accessibilityLabel={column().title}
                  class="w-[220px] flex-none rounded-(--radius) border border-border bg-surface-2 p-2 gap-2 min-h-[560px]"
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
                  <Each
                    of={column().tasks}
                    key={(t: Task) => t.id}
                  >
                    {(task) => (
                      <TaskCard
                        testID={`task-card-${task().id}`}
                        task={task()}
                        agents={props.agents}
                        onSelectAssignee={props.onSelectAssignee}
                      />
                    )}
                  </Each>
                </View>
              )}
            </Each>
          </View>
        </Scroll>
      </If>
    </View>
  );
}
