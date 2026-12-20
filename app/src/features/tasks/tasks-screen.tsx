import { Scroll, Text, View, signal } from "nsh";
import type { DaemonClient } from "../../api";
import type { Agent, AgentId, Task, TaskId } from "../../generated";
import { EmptyState, LoadingIndicator } from "../../ui";
import { bindBoardOverlaps } from "./board-overlaps";
import { groupTasksByStatus, type TaskColumn } from "./group-tasks";
import { TaskCard } from "./task-card";
import { TaskDetail } from "./task-detail";

function assigneeName(
  assignee: AgentId | undefined,
  agents: readonly Agent[],
): string | undefined {
  if (assignee == null) {
    return undefined;
  }
  return agents.find((a) => a.id === assignee)?.name;
}

export type TasksScreenProps = {
  readonly tasks: readonly Task[] | null;
  readonly agents: readonly Agent[];
  readonly client: DaemonClient;
  readonly loading?: boolean;
  readonly onSelectAssignee?: (agentId: AgentId) => void;
  readonly onOpenRules?: () => void;
};

/**
 * Kanban board with optional right-hand task detail panel.
 */
export function TasksScreen(props: TasksScreenProps) {
  const selectedId = signal<TaskId | null>(null);
  const boardOverlaps = bindBoardOverlaps({
    client: props.client,
    tasks: () => props.tasks,
  });
  const empty =
    props.tasks != null &&
    props.tasks.length === 0 &&
    props.loading !== true;
  const columns = () =>
    props.tasks != null ? groupTasksByStatus(props.tasks) : [];
  const selectedTask = (): Task | null => {
    const id = selectedId();
    if (id == null || props.tasks == null) {
      return null;
    }
    return props.tasks.find((t) => t.id === id) ?? null;
  };

  return (
    <View testID="tasks-screen" class="flex-1 min-w-0 min-h-0 flex-col bg-background overflow-hidden">
      <View class="px-5 pt-[18px] pb-3 flex-none">
        <Text class="text-[20px] leading-[26px] font-semibold text-foreground">
          Tasks
        </Text>
      </View>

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
        <View
          class="flex-1 min-h-0 min-w-0"
          style={{
            flexDirection: "row",
            alignItems: "stretch",
            overflow: "hidden",
          }}
        >
          <View
            style={{
              flexGrow: 1,
              flexShrink: 1,
              flexBasis: 0,
              minWidth: 0,
              minHeight: 0,
              overflow: "hidden",
            }}
          >
            <Scroll
              testID="tasks-board"
              style={{ flexGrow: 1, flexShrink: 1, flexBasis: 0, minWidth: 0 }}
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
                      <Each of={column().tasks} key={(t: Task) => t.id}>
                        {(task) => (
                          <TaskCard
                            testID={`task-card-${task().id}`}
                            task={task()}
                            agents={props.agents}
                            selected={selectedId() === task().id}
                            onSelect={(picked) => selectedId.set(picked.id)}
                            onSelectAssignee={props.onSelectAssignee}
                            overlaps={boardOverlaps.overlaps()}
                            tasks={props.tasks ?? []}
                          />
                        )}
                      </Each>
                    </View>
                  )}
                </Each>
              </View>
            </Scroll>
          </View>
          <If when={selectedTask()}>
            {(task) => (
              <View
                style={{
                  flexGrow: 0,
                  flexShrink: 0,
                  flexBasis: 420,
                  width: 420,
                  alignSelf: "stretch",
                }}
              >
                <TaskDetail
                  task={task()}
                  client={props.client}
                  agents={props.agents}
                  agentName={assigneeName(task().assignee, props.agents)}
                  onClose={() => selectedId.set(null)}
                  onOpenRules={props.onOpenRules}
                  onOpenAgent={props.onSelectAssignee}
                />
              </View>
            )}
          </If>
        </View>
      </If>
    </View>
  );
}
