import { Text, View, cleanup, effect, signal } from "nsh";
import { errorMessage, type DaemonClient } from "../../api";
import {
  getReviewerPolicy,
  listTaskReviews,
  onTaskReviewChanged,
} from "../../api/reviewer";
import type { ProjectId, TaskId, TaskReviewRecordDto } from "../../generated";
import { Banner, Button, Icon, Panel } from "../../ui";
import {
  REVIEWER_DECIDE_NOTE,
  REVIEWER_HEADING,
  reviewIsOpen,
  reviewStateLine,
} from "./reviewer-copy";
import { ReviewRecord } from "./reviewer-record";

export type ReviewerBlockProps = {
  readonly client: DaemonClient;
  readonly project: ProjectId;
  readonly task: TaskId;
  readonly onOpenChange?: (open: boolean) => void;
};

/**
 * Task Review tab: latest reviewer record, findings, earlier reviews.
 */
export function ReviewerBlock(props: ReviewerBlockProps) {
  const records = signal<TaskReviewRecordDto[]>([]);
  const enabled = signal(false);
  const loaded = signal(false);
  const error = signal<string | null>(null);
  const earlierOpen = signal(false);

  async function reload(): Promise<void> {
    try {
      const [policy, next] = await Promise.all([
        getReviewerPolicy(props.client, props.project),
        listTaskReviews(props.client, props.project, props.task),
      ]);
      enabled.set(policy.enabled);
      records.set(next);
      error.set(null);
      loaded.set(true);
      const latest = next[next.length - 1];
      props.onOpenChange?.(latest != null && reviewIsOpen(latest.state));
    } catch (caught) {
      error.set(errorMessage(caught));
      loaded.set(true);
      props.onOpenChange?.(false);
    }
  }

  effect(() => {
    props.project;
    props.task;
    void reload();
    const stop = onTaskReviewChanged(props.client, (project, task) => {
      if (project === props.project && task === props.task) {
        void reload();
      }
    });
    cleanup(stop);
  });

  const latest = () => {
    const list = records();
    return list.length === 0 ? null : (list[list.length - 1] ?? null);
  };
  const earlier = () => records().slice(0, Math.max(0, records().length - 1));
  const visible = () =>
    loaded() && (enabled() || records().length > 0 || error() != null);
  const headingState = () => {
    const record = latest();
    return record == null ? null : reviewStateLine(record.state);
  };
  const cancelled = () => latest()?.state.kind === "cancelled";

  return (
    <If when={visible()}>
      <Panel testID="reviewer-block" class="px-4 py-3 gap-2.5">
        <View class="flex-row items-center gap-2">
          <Icon name="eye" size={16} color="fg-2" decorative />
          <Text
            testID="reviewer-heading"
            class="text-[13px] font-semibold text-foreground"
          >
            {REVIEWER_HEADING}
          </Text>
          <If when={headingState() != null}>
            <Text
              testID="reviewer-state"
              class={
                cancelled()
                  ? "text-[13px] text-muted-foreground"
                  : "text-[13px] text-foreground"
              }
            >
              {headingState()}
            </Text>
          </If>
        </View>
        <If when={error() != null}>
          <Banner
            tone="fail"
            testID="reviewer-block-error"
            class="rounded-(--radius) border border-border"
          >
            <Text class="text-[13px] leading-[18px] text-foreground">{error()}</Text>
          </Banner>
        </If>
        <If when={latest() != null}>
          <ReviewRecord record={latestRecord(latest)} hideState />
        </If>
        <If when={earlier().length > 0}>
          <Button
            testID="reviewer-earlier"
            label={`Earlier reviews (${earlier().length})`}
            variant="ghost"
            size="sm"
            onPress={() => earlierOpen.update((open) => !open)}
            class="self-start"
          />
          <If when={earlierOpen()}>
            <Each of={earlier()} key={(row) => row.id}>
              {(row) => <ReviewRecord record={row} earlier />}
            </Each>
          </If>
        </If>
      </Panel>
    </If>
  );
}

/** One-line note under Approve / Send back while a review is open. */
export function ReviewerDecideNote(props: { readonly open: boolean }) {
  return (
    <If when={props.open}>
      <Text
        testID="reviewer-decide-note"
        class="text-[12px] leading-[16px] text-muted-foreground"
      >
        {REVIEWER_DECIDE_NOTE}
      </Text>
    </If>
  );
}

function latestRecord(
  latest: () => TaskReviewRecordDto | null,
): () => TaskReviewRecordDto {
  return () => latest() as TaskReviewRecordDto;
}
