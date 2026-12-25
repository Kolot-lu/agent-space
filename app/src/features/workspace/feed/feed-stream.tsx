import { List, Text, View, computed, signal } from "nsh";
import { createAttachmentCache, type DaemonClient } from "../../../api";
import type {
  Agent,
  AgentEvent,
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
import {
  buildTranscriptItems,
  visibleTranscriptItems,
  type TranscriptItem,
} from "../transcript";
import { createFeedActivity, toggleExpandedId } from "./feed-activity";
import { FeedEntryRow } from "./feed-entry-row";
import { interleaveByTime, type StreamRow } from "./feed-helpers";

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
};

/**
 * Time-ordered Feed: coordinator activity, report cards, status and autonomy lines.
 */
export function FeedStream(props: FeedStreamProps) {
  const expandedOutputIds = signal<ReadonlySet<string>>(new Set());
  const attachmentCache = createAttachmentCache(props.client);
  const lightbox = createActivityLightbox();
  const activity = createFeedActivity({
    client: () => props.client,
    coordinatorId: () => props.coordinatorId,
  });

  const rows = (): RowModel[] => {
    const timed = timedActivity(
      visibleTranscriptItems(
        buildTranscriptItems(activity.events()),
        props.pending ?? [],
      ),
      activity.events(),
    );
    const feedRows: FeedRowModel[] = props.entries.map((entry) => ({
      source: "feed",
      id: `feed-${entry.id}`,
      at: entry.at,
      entry,
    }));
    return interleaveByTime([...timed, ...feedRows]) as Array<
      ActivityRowModel | FeedRowModel
    >;
  };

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

function timedActivity(
  items: readonly TranscriptItem[],
  events: readonly AgentEvent[],
): ActivityRowModel[] {
  const atBySeq = new Map(events.map((event) => [String(event.seq), event.at]));
  return items.map((item) => ({
    source: "activity" as const,
    id: `activity-${item.id}`,
    at: atBySeq.get(item.id) ?? 0,
    item,
  }));
}
