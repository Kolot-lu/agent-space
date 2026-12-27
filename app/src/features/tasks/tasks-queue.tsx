import { Scroll, Text, View, cleanup, computed, effect, linkedSignal, signal, untracked } from "nsh";
import {
  loadPrModeRepos,
  onMergeQueueChanged,
  type DaemonClient,
  type PrModeRepos,
} from "../../api";
import type {
  Agent,
  MergeEntryDto,
  Overlap,
  Project,
  ProjectRepo,
  Task,
  TaskId,
} from "../../generated";
import { EmptyState, LoadingIndicator } from "../../ui";
import { onlyVisible } from "./task-filters";
import {
  cancelQueueTask,
  reloadTasksQueue,
  retryQueueEntry,
  upsertQueueEntry,
} from "./tasks-queue-data";
import { TasksQueueSection } from "./tasks-queue-section";
import {
  QUEUE_INTRO,
  queueCount,
  queueSections,
  visibleQueue,
  type QueueSection,
} from "./tasks-queue-text";
import { waitingReviewTasks } from "./tasks-queue-wait";

export type TasksQueueProps = {
  readonly client: DaemonClient;
  readonly project: Project;
  readonly tasks: readonly Task[] | null;
  readonly agents: readonly Agent[];
  readonly overlaps: readonly Overlap[];
  /** Tasks that pass the header filters; null shows every task. */
  readonly visibleIds?: ReadonlySet<TaskId> | null;
  readonly selectedId: TaskId | null;
  readonly onSelect: (taskId: TaskId) => void;
  readonly onOpenRepositories?: () => void;
};

/**
 * Per-repository merge queue for the Tasks → Merge queue view.
 */
export function TasksQueue(props: TasksQueueProps) {
  const entries = signal<MergeEntryDto[]>([]);
  // A saved project brings its repositories with it, so they need no read.
  const repos = linkedSignal<ProjectRepo[]>(() => props.project.repos);
  const prMode = signal<PrModeRepos>(new Map());
  const loading = signal(true);
  const busy = signal(false);
  const error = signal<string | null>(null);
  const filtered = () => props.visibleIds != null;
  const shownTasks = () => onlyVisible(props.tasks, props.visibleIds ?? null);
  const shownEntries = () => {
    const visible = props.visibleIds ?? null;
    return visible == null
      ? entries()
      : entries().filter((entry) => visible.has(entry.task));
  };
  const sections = () => queueSections(repos(), shownEntries());
  const empty = () =>
    !loading() &&
    queueCount(shownEntries()) === 0 &&
    waitingCount(repos(), shownTasks(), props.agents, shownEntries()) === 0 &&
    sections().every((section) => section.optedIn);

  const projectId = computed(() => props.project.id);
  effect(() => {
    const client = props.client;
    const id = projectId();
    const project = untracked(() => props.project);
    // Start after this run: the loads write signals straight away.
    queueMicrotask(() => {
      loading.set(true);
      void loadPrModeRepos(client, id).then((modes) => prMode.set(modes));
      void reloadTasksQueue(client, project, entries, repos, error).finally(() =>
        loading.set(false),
      );
    });
    const stop = onMergeQueueChanged(client, (changedProject, entry) => {
      if (changedProject !== id) {
        return;
      }
      entries.update((list) => upsertQueueEntry(list, entry));
    });
    cleanup(stop);
  });

  return (
    <Scroll
      testID="tasks-queue"
      class="flex-1 min-h-0"
      contentClass="px-5 pb-5 gap-3"
    >
      <Text class="text-[13px] leading-[18px] text-muted-foreground">
        {QUEUE_INTRO}
      </Text>
      <If when={loading()}>
        <LoadingIndicator testID="tasks-queue-loading" label="Loading merge queue" />
      </If>
      <If when={error() != null}>
        <Text testID="tasks-queue-error" class="text-[13px] text-destructive">
          {error()}
        </Text>
      </If>
      <If when={empty()}>
        <EmptyState
          testID="tasks-queue-empty"
          title={filtered() ? "Nothing matches the filters" : "Merge queue is empty"}
          description={
            filtered()
              ? "No queued or waiting task fits the selected phase, role and plan node."
              : "Approved tasks wait here while their repository checks run."
          }
        />
      </If>
      <If when={!loading() && !empty()}>
        <Each of={sections()} key={(section: QueueSection) => section.repo.id}>
          {(section) => (
            <TasksQueueSection
              client={props.client}
              section={section()}
              repos={repos()}
              entries={visibleQueue(shownEntries())}
              tasks={shownTasks()}
              agents={props.agents}
              overlaps={props.overlaps}
              selectedId={props.selectedId}
              busy={busy()}
              prHost={prMode().get(section().repo.id) ?? null}
              onSelect={props.onSelect}
              onOpenRepositories={props.onOpenRepositories}
              onRetry={(id) =>
                void retryQueueEntry(props.client, id, busy, error, entries)
              }
              onCancel={(task) =>
                void cancelQueueTask(
                  props.client,
                  task,
                  props.project,
                  busy,
                  error,
                  entries,
                  repos,
                )
              }
            />
          )}
        </Each>
      </If>
    </Scroll>
  );
}

function waitingCount(
  repos: readonly ProjectRepo[],
  tasks: readonly Task[] | null,
  agents: readonly Agent[],
  entries: readonly MergeEntryDto[],
): number {
  return repos.reduce(
    (sum, repo) =>
      sum + waitingReviewTasks(repo, repos, tasks, agents, entries).length,
    0,
  );
}
