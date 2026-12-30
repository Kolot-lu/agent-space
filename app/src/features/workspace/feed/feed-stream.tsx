import { List, Text, View, computed, signal } from "nsh";
import { createAttachmentCache, type DaemonClient } from "../../../api";
import type {
  Agent,
  AgentId,
  FeedEntryDto,
  PermissionRequest,
  ReportDto,
  Task,
  TaskId,
} from "../../../generated";
import {
  Button,
  ImageLightbox,
  JumpToLatestButton,
  createJumpToLatest,
} from "../../../ui";
import { createActivityLightbox } from "../activity-lightbox";
import { ActivityRow } from "../activity-row";
import { createAgentTranscript, toggleExpandedId } from "../agent-transcript";
import { visibleTranscriptItems, type TranscriptItem } from "../transcript";
import { replyIsWaiting } from "../waiting-reply";
import { FeedEntryRow } from "./feed-entry-row";
import { interleaveByTime, sortFeedByTime, type StreamRow } from "./feed-helpers";

type ActivityRowModel = StreamRow & {
  readonly source: "activity";
  readonly item: TranscriptItem;
};

type FeedRowModel = StreamRow & { readonly source: "feed" };

type RowModel = ActivityRowModel | FeedRowModel;

export type FeedStreamProps = {
  readonly client: DaemonClient;
  readonly coordinatorId: AgentId | null;
  readonly pending?: readonly PermissionRequest[];
  readonly entries: readonly FeedEntryDto[];
  readonly reports: readonly ReportDto[];
  readonly agents: readonly Agent[];
  readonly tasks?: readonly Task[] | null;
  readonly hasMore: boolean;
  readonly loadingOlder: boolean;
  readonly onLoadOlder: () => void;
  readonly onOpenTask?: (taskId: TaskId) => void;
  readonly onOpenQuestion?: (questionId: string) => void;
  /** Texts of the open questions made from coordinator replies; their reply gets a mark. */
  readonly waitingReplies?: readonly string[];
};

/**
 * Time-ordered Feed: coordinator activity, report cards, status and autonomy lines.
 */
export function FeedStream(props: FeedStreamProps) {
  const expandedOutputIds = signal<ReadonlySet<string>>(new Set());
  const attachmentCache = createAttachmentCache(props.client);
  const lightbox = createActivityLightbox();
  const activity = createAgentTranscript({
    client: () => props.client,
    agentId: () => props.coordinatorId,
  });

  // Row objects are kept per source object, so a redraw leaves finished rows as they are.
  const activityModels = new WeakMap<TranscriptItem, ActivityRowModel>();
  const feedModels = new WeakMap<FeedEntryDto, FeedRowModel>();
  const feedRows = computed(() =>
    sortFeedByTime(props.entries).map((entry) => {
      let row = feedModels.get(entry);
      if (row == null) {
        row = { source: "feed", id: `feed-${entry.id}`, at: entry.at, entry };
        feedModels.set(entry, row);
      }
      return row;
    }),
  );
  const activityRows = computed(() => {
    const { items, ats } = activity.transcript();
    let index = 0;
    // The shown rows are the items in order, some left out and permission rows retitled.
    return visibleTranscriptItems(items, props.pending ?? []).map((item) => {
      while (items[index]!.id !== item.id) {
        index += 1;
      }
      let row = activityModels.get(item);
      if (row == null) {
        row = { source: "activity", id: `activity-${item.id}`, at: ats[index]!, item };
        activityModels.set(item, row);
      }
      return row;
    });
  });
  const rows = computed((): RowModel[] => interleaveByTime(activityRows(), feedRows()));

  const jump = createJumpToLatest(() => rows().length);

  return (
    <View testID="feed-stream" class="flex-1 min-h-0 px-5 py-3 gap-2">
      <If when={activity.error() != null && activity.error() !== ""}>
        <Text
          testID="feed-activity-error"
          class="text-[12px] leading-[16px] text-destructive"
        >
          {activity.error()}
        </Text>
      </If>
      <If when={activity.ready()}>
        <View class="flex-1 min-h-0 overflow-hidden">
          <If when={props.hasMore}>
            <View class="px-3 pt-2 flex-none">
              <Button
                label={props.loadingOlder ? "Loading…" : "Load older"}
                size="sm"
                variant="ghost"
                testID="feed-load-older"
                disabled={props.loadingOlder}
                onPress={() => props.onLoadOlder()}
              />
            </View>
          </If>
          <List
            testID="feed-stream-log"
            each={rows()}
            keyExtractor={(row) => row.id}
            estimatedItemSize={56}
            ref={jump.bindList}
            onScroll={jump.onScroll}
            initialScrollAtEnd
            maintainVisibleContentPosition={{ autoscrollToBottomThreshold: 48 }}
            contentClass="px-3 py-2.5"
            class="flex-1"
          >
            {(row) => {
              const kind = computed(() => row().source);
              return (
                <View>
                  <If when={kind() === "activity"}>
                    <ActivityRow
                      item={() => (row() as ActivityRowModel).item}
                      isOutputExpanded={(itemId) =>
                        expandedOutputIds().has(itemId)
                      }
                      onToggleOutput={(itemId) =>
                        expandedOutputIds.set(
                          toggleExpandedId(expandedOutputIds(), itemId),
                        )
                      }
                      attachmentCache={attachmentCache}
                      onOpenImage={lightbox.open}
                      isWaiting={(reply) =>
                        replyIsWaiting(reply, props.waitingReplies ?? [])
                      }
                    />
                  </If>
                  <If when={kind() === "feed"}>
                    <FeedEntryRow
                      row={() => row() as FeedRowModel}
                      reports={() => props.reports}
                      agents={() => props.agents}
                      tasks={() => props.tasks}
                      onOpenTask={props.onOpenTask}
                      onOpenQuestion={props.onOpenQuestion}
                    />
                  </If>
                </View>
              );
            }}
          </List>
          <JumpToLatestButton state={jump} testID="feed-stream-jump" />
        </View>
      </If>
      <If when={!activity.ready()}>
        <Text
          testID="feed-stream-loading"
          class="font-mono text-[12px] leading-[18px] text-muted-foreground"
        >
          Loading…
        </Text>
      </If>
      <ImageLightbox
        open={lightbox.current() != null}
        src={lightbox.current()?.src ?? null}
        caption={lightbox.current()?.caption ?? ""}
        testID="feed-activity-lightbox"
        onClose={lightbox.close}
      />
    </View>
  );
}
