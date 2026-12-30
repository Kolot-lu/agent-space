import { Text, View, cleanup, computed, effect, signal } from "nsh";
import {
  getMergeQueue,
  onMergeQueueChanged,
  type DaemonClient,
} from "../../api";
import type { Agent, AgentId, MergeEntryDto, Project, Task, TaskId } from "../../generated";
import { SegmentedControl } from "../../ui";
import { bindBoardOverlaps } from "./board-overlaps";
import { bindForgeLinks } from "./forge-links";
import { TaskFiltersBar } from "./task-filters-bar";
import { bindTaskFilters } from "./task-filters-state";
import { TasksBoard } from "./tasks-board";
import { TasksDetailPane } from "./tasks-detail-pane";
import { TasksQueue } from "./tasks-queue";
import { upsertQueueEntry } from "./tasks-queue-data";
import { queueCount, queueTabLabel } from "./tasks-queue-text";

type TasksView = "board" | "queue";

export type TasksScreenProps = {
  readonly project: Project;
  readonly tasks: readonly Task[] | null;
  readonly agents: readonly Agent[];
  readonly client: DaemonClient;
  readonly loading?: boolean;
  readonly onSelectAssignee?: (agentId: AgentId) => void;
  /** A task to open on mount, from the Commands page. */
  readonly openTaskId?: TaskId | null;
  readonly onOpenRules?: () => void;
  readonly onOpenRepositories?: () => void;
};

/**
 * Tasks screen: Board and Merge queue views.
 */
export function TasksScreen(props: TasksScreenProps) {
  const selectedId = signal<TaskId | null>(null);
  const view = signal<TasksView>("board");
  const queueEntries = signal<MergeEntryDto[]>([]);
  // By id: saving the open project must not read its queue and links again.
  const projectId = computed(() => props.project.id);
  const boardOverlaps = bindBoardOverlaps({
    client: props.client,
    tasks: () => props.tasks,
  });
  const forgeLinks = bindForgeLinks({
    client: () => props.client,
    project: projectId,
  });
  const taskFilters = bindTaskFilters({
    client: props.client,
    project: () => props.project,
    tasks: () => props.tasks,
    agents: () => props.agents,
  });
  effect(() => {
    const id = props.openTaskId;
    if (id != null) {
      queueMicrotask(() => selectedId.set(id));
    }
  });
  const selected = () =>
    props.tasks?.find((task) => task.id === selectedId()) ?? null;

  effect(() => {
    const client = props.client;
    const project = projectId();
    void getMergeQueue(client, project)
      .then((entries) => queueEntries.set(entries))
      .catch(() => undefined);
    const stop = onMergeQueueChanged(client, (changedProject, entry) => {
      if (changedProject !== project) {
        return;
      }
      queueEntries.update((list) => upsertQueueEntry(list, entry));
    });
    cleanup(stop);
  });

  return (
    <View testID="tasks-screen" class="flex-1 min-w-0 min-h-0 flex-row bg-background overflow-hidden">
      <View class="flex-1 min-w-0 min-h-0 flex-col">
        <View class="px-5 pt-[18px] pb-3 flex-none flex-row flex-wrap items-center gap-2">
          <Text class="text-[20px] leading-[26px] font-semibold text-foreground">
            Tasks
          </Text>
          <View class="self-center">
            <SegmentedControl
              testID="tasks-view"
              accessibilityLabel="Tasks view"
              value={view()}
              onChange={(next) => view.set(next)}
              options={[
                { value: "board", label: "Board", icon: "kanban" },
                {
                  value: "queue",
                  label: queueTabLabel(queueCount(queueEntries())),
                  icon: "list",
                },
              ]}
            />
          </View>
          <View class="flex-1" />
          <TaskFiltersBar
            filters={taskFilters.filters()}
            options={taskFilters.options()}
            chips={taskFilters.chips()}
            onChange={taskFilters.setFilter}
            onRemove={(key) => taskFilters.setFilter(key, key === "query" ? "" : "all")}
            onClear={taskFilters.clear}
          />
        </View>

        <If when={view() === "board"}>
          <TasksBoard
            tasks={props.tasks}
            agents={props.agents}
            client={props.client}
            loading={props.loading}
            selectedId={selectedId}
            overlaps={boardOverlaps.overlaps()}
            visibleIds={taskFilters.visible()}
            showCancelled={taskFilters.filters().query.trim() !== ""}
            onSelectAssignee={props.onSelectAssignee}
            forgeLinks={forgeLinks()}
          />
        </If>
        <If when={view() === "queue"}>
          <TasksQueue
            client={props.client}
            project={props.project}
            tasks={props.tasks}
            agents={props.agents}
            overlaps={boardOverlaps.overlaps()}
            visibleIds={taskFilters.visible()}
            selectedId={selectedId()}
            onSelect={(id) => selectedId.set(id)}
            onOpenRepositories={props.onOpenRepositories}
          />
        </If>
      </View>
      <If when={selected()}>
        {(task) => (
          <TasksDetailPane
            task={task()}
            client={props.client}
            agents={props.agents}
            onClose={() => selectedId.set(null)}
            onSelectAssignee={props.onSelectAssignee}
            onOpenRules={props.onOpenRules}
            tasks={props.tasks ?? []}
            onSelectTask={(id) => selectedId.set(id)}
          />
        )}
      </If>
    </View>
  );
}
