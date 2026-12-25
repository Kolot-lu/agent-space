import { Text, View, cleanup, effect, signal, type Signal } from "nsh";
import {
  cancelMerge,
  getMergeQueue,
  onMergeQueueChanged,
  retryMerge,
  type DaemonClient,
} from "../../api";
import type { MergeEntryDto, ProjectId, TaskId } from "../../generated";
import { Banner, Button } from "../../ui";
import {
  canCancelMerge,
  canRetryMerge,
  mergeQueueLine,
} from "./review-merge-queue-text";
import { taskHoldsQueue } from "./tasks-queue-text";

export type ReviewMergeQueueProps = {
  readonly client: DaemonClient;
  readonly project: ProjectId;
  readonly task: TaskId;
  readonly onHeldChange?: (held: boolean) => void;
};

/**
 * Live merge-queue state for the open Review tab.
 */
export function ReviewMergeQueue(props: ReviewMergeQueueProps) {
  const entries = signal<MergeEntryDto[]>([]);
  const busy = signal(false);
  const error = signal<string | null>(null);
  const mine = () =>
    entries().filter(
      (entry) =>
        entry.task === props.task &&
        entry.step.type !== "cancelled" &&
        entry.step.type !== "merged",
    );

  effect(() => {
    const client = props.client;
    const project = props.project;
    void reload(client, project, entries, error);
    const stop = onMergeQueueChanged(client, (changedProject, entry) => {
      if (changedProject !== project) {
        return;
      }
      entries.update((list) => upsertEntry(list, entry));
    });
    cleanup(stop);
  });

  effect(() => {
    const held = taskHoldsQueue(props.task, entries());
    // The host writes its state in the callback: not inside this run.
    queueMicrotask(() => props.onHeldChange?.(held));
  });

  return (
    <If when={mine().length > 0}>
      <View testID="review-merge-queue" class="gap-2">
        <Each of={mine()} key={(entry: MergeEntryDto) => entry.id}>
          {(entry) => (
            <QueueRow
              entry={entry()}
              all={entries()}
              busy={busy()}
              onRetry={() => void runRetry(props.client, entry().id, busy, error, entries)}
              onCancel={() =>
                void runCancel(props.client, props.task, busy, error, entries, props.project)
              }
            />
          )}
        </Each>
        <If when={error() != null}>
          <Text testID="review-merge-queue-error" class="text-[13px] text-destructive">
            {error()}
          </Text>
        </If>
      </View>
    </If>
  );
}

function QueueRow(props: {
  readonly entry: MergeEntryDto;
  readonly all: readonly MergeEntryDto[];
  readonly busy: boolean;
  readonly onRetry: () => void;
  readonly onCancel: () => void;
}) {
  const blocked = () => canRetryMerge(props.entry.step);
  const failed = () =>
    props.entry.step.type === "blocked" || props.entry.step.type === "sent_back";
  return (
    <Banner
      tone={failed() ? "warn" : "info"}
      icon={failed() ? "warn" : "activity"}
      testID={`review-merge-queue-${props.entry.step.type}`}
      class="rounded-(--radius) border border-border"
      actions={
        <View class="flex-row items-center gap-1.5">
          <If when={blocked()}>
            <Button
              testID="review-merge-retry"
              label="Retry"
              size="sm"
              disabled={props.busy}
              onPress={props.onRetry}
            />
          </If>
          <If when={canCancelMerge(props.entry.step)}>
            <Button
              testID="review-merge-cancel"
              label="Cancel"
              size="sm"
              variant="ghost"
              disabled={props.busy}
              onPress={props.onCancel}
            />
          </If>
        </View>
      }
    >
      <Text class="text-[13px] leading-[18px] text-foreground">
        {mergeQueueLine(props.entry, props.all)}
      </Text>
    </Banner>
  );
}

async function reload(
  client: DaemonClient,
  project: ProjectId,
  entries: Signal<MergeEntryDto[]>,
  error: Signal<string | null>,
): Promise<void> {
  try {
    entries.set(await getMergeQueue(client, project));
    error.set(null);
  } catch (caught) {
    error.set(caught instanceof Error ? caught.message : String(caught));
  }
}

async function runRetry(
  client: DaemonClient,
  entry: MergeEntryDto["id"],
  busy: Signal<boolean>,
  error: Signal<string | null>,
  entries: Signal<MergeEntryDto[]>,
): Promise<void> {
  busy.set(true);
  try {
    const updated = await retryMerge(client, entry);
    entries.update((list) => upsertEntry(list, updated));
    error.set(null);
  } catch (caught) {
    error.set(caught instanceof Error ? caught.message : String(caught));
  } finally {
    busy.set(false);
  }
}

async function runCancel(
  client: DaemonClient,
  task: TaskId,
  busy: Signal<boolean>,
  error: Signal<string | null>,
  entries: Signal<MergeEntryDto[]>,
  project: ProjectId,
): Promise<void> {
  busy.set(true);
  try {
    await cancelMerge(client, task);
    await reload(client, project, entries, error);
  } catch (caught) {
    error.set(caught instanceof Error ? caught.message : String(caught));
  } finally {
    busy.set(false);
  }
}

function upsertEntry(
  list: readonly MergeEntryDto[],
  entry: MergeEntryDto,
): MergeEntryDto[] {
  const index = list.findIndex((item) => item.id === entry.id);
  if (index < 0) {
    return [...list, entry];
  }
  return list.map((item) => (item.id === entry.id ? entry : item));
}
