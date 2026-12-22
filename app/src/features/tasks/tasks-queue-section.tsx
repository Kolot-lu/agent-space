import { Text, View } from "nsh";
import { prModeNote, type DaemonClient } from "../../api";
import type {
  Agent,
  MergeEntryDto,
  Overlap,
  ProjectRepo,
  Task,
  TaskId,
} from "../../generated";
import { Button, Chip, EmptyState, Panel } from "../../ui";
import { TasksQueueRow } from "./tasks-queue-row";
import { NO_CHECKS_COPY, repoQueueNote, type QueueSection } from "./tasks-queue-text";
import { TasksQueueWaitRow } from "./tasks-queue-wait-row";
import { waitingReviewTasks } from "./tasks-queue-wait";

export type TasksQueueSectionProps = {
  readonly client: DaemonClient;
  readonly section: QueueSection;
  readonly repos: readonly ProjectRepo[];
  readonly entries: readonly MergeEntryDto[];
  readonly tasks: readonly Task[] | null;
  readonly agents: readonly Agent[];
  readonly overlaps: readonly Overlap[];
  readonly selectedId: TaskId | null;
  readonly busy: boolean;
  /** Host that runs merge checks through pull requests for this repository. */
  readonly prHost?: string | null;
  readonly onSelect: (taskId: TaskId) => void;
  readonly onOpenRepositories?: () => void;
  readonly onRetry: (id: MergeEntryDto["id"]) => void;
  readonly onCancel: (task: MergeEntryDto["task"]) => void;
};

/**
 * One repository block on the Merge queue view, including wait-for-review rows.
 */
export function TasksQueueSection(props: TasksQueueSectionProps) {
  const waits = () =>
    waitingReviewTasks(
      props.section.repo,
      props.repos,
      props.tasks,
      props.agents,
      props.entries,
    );
  const rows = () => props.section.entries;
  const showList = () => rows().length > 0 || waits().length > 0;
  return (
    <View
      testID={`tasks-queue-repo-${props.section.repo.id}`}
      class="gap-1.5"
    >
      <View class="flex-row items-center gap-2">
        <Chip label={props.section.repo.name} icon="branch" />
        <Text class="text-[12px] leading-[16px] text-muted-foreground">
          {props.prHost != null
            ? prModeNote(props.prHost)
            : repoQueueNote(props.section)}
        </Text>
      </View>
      <If when={!props.section.optedIn && props.prHost == null}>
        <EmptyState
          testID={`tasks-queue-no-checks-${props.section.repo.id}`}
          title="No merge checks"
          description={NO_CHECKS_COPY}
          class="py-6"
          action={
            <Button
              label="Repositories"
              size="sm"
              variant="link"
              onPress={() => props.onOpenRepositories?.()}
              testID={`tasks-queue-repositories-${props.section.repo.id}`}
            />
          }
        />
      </If>
      <If when={props.section.optedIn && !showList()}>
        <EmptyState
          testID={`tasks-queue-repo-empty-${props.section.repo.id}`}
          title="Nothing in this queue"
          description="Approved tasks for this repository will appear here."
          class="py-6"
        />
      </If>
      <If when={showList()}>
        <Panel testID={`tasks-queue-list-${props.section.repo.id}`} class="overflow-hidden">
          <Each of={rows()} key={(entry: MergeEntryDto) => entry.id}>
            {(entry) => (
              <TasksQueueRow
                client={props.client}
                entry={entry()}
                entries={props.entries}
                tasks={props.tasks}
                overlaps={props.overlaps}
                selectedId={props.selectedId}
                busy={props.busy}
                last={waits().length === 0 && rows()[rows().length - 1]?.id === entry().id}
                onSelect={props.onSelect}
                onRetry={() => props.onRetry(entry().id)}
                onCancel={() => props.onCancel(entry().task)}
              />
            )}
          </Each>
          <Each of={waits()} key={(task: Task) => task.id}>
            {(task) => (
              <TasksQueueWaitRow
                task={task()}
                tasks={props.tasks ?? []}
                overlaps={props.overlaps}
                place={rows().length + waits().findIndex((item) => item.id === task().id) + 1}
                selectedId={props.selectedId}
                last={waits()[waits().length - 1]?.id === task().id}
                onSelect={props.onSelect}
              />
            )}
          </Each>
        </Panel>
      </If>
    </View>
  );
}
