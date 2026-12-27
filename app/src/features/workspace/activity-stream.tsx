import { Text, View, computed, signal } from "nsh";
import { createAttachmentCache, type DaemonClient } from "../../api";
import type { AgentId, PermissionRequest } from "../../generated";
import { ImageLightbox, LogView } from "../../ui";
import { createActivityLightbox } from "./activity-lightbox";
import { ActivityRow } from "./activity-row";
import { createAgentTranscript } from "./agent-transcript";
import { visibleTranscriptItems, type TranscriptItem } from "./transcript";

export type ActivityStreamProps = {
  readonly agentId: AgentId;
  readonly client: DaemonClient;
  /** Pending permission requests (answered ones hide their timeline row). */
  readonly pending?: readonly PermissionRequest[];
  /** Called when a turn finishes (e.g. refresh unread). */
  readonly onTurnFinished?: () => void;
  /** Provider display name for limit timeline rows. */
  readonly providerName?: string;
};

/**
 * Agent activity timeline: history via paged `tail_events`, live via subscribe.
 * Live events that arrive before history loads are kept and merged by seq.
 * The list mounts after history is ready so it opens scrolled to the latest item.
 */
export function ActivityStream(props: ActivityStreamProps) {
  const expandedOutputIds = signal<ReadonlySet<string>>(new Set());
  // A replaced client gets its own cache.
  const shownClient = computed(() => props.client);
  const attachmentCache = computed(() => createAttachmentCache(shownClient()));
  const lightbox = createActivityLightbox();
  const timeline = createAgentTranscript({
    client: () => props.client,
    agentId: () => props.agentId,
    onReset: () => expandedOutputIds.set(new Set()),
    onTurnFinished: () => props.onTurnFinished?.(),
  });
  const rows = computed(() =>
    visibleTranscriptItems(timeline.transcript().items, props.pending ?? []),
  );

  function isOutputExpanded(itemId: string): boolean {
    return expandedOutputIds().has(itemId);
  }

  function toggleOutput(itemId: string): void {
    const next = new Set(expandedOutputIds());
    if (next.has(itemId)) {
      next.delete(itemId);
    } else {
      next.add(itemId);
    }
    expandedOutputIds.set(next);
  }

  return (
    <View testID="workspace-activity" class="flex-1 min-h-0 px-5 py-3 gap-2">
      <If when={timeline.error() != null && timeline.error() !== ""}>
        <Text
          testID="workspace-activity-error"
          class="text-[12px] leading-[16px] text-destructive"
        >
          {timeline.error()}
        </Text>
      </If>
      <If when={timeline.ready()}>
        <LogView
          testID="workspace-activity-log"
          class="flex-1 min-h-0"
          lines={rows()}
          estimatedItemSize={28}
          followEnd
          selectable
          tone="page"
        >
          {(item) => (
            <ActivityRow
              item={item as () => TranscriptItem}
              isOutputExpanded={isOutputExpanded}
              onToggleOutput={toggleOutput}
              providerName={props.providerName}
              attachmentCache={attachmentCache()}
              onOpenImage={lightbox.open}
            />
          )}
        </LogView>
      </If>
      <If when={!timeline.ready()}>
        <View
          testID="workspace-activity-loading"
          class="flex-1 min-h-0 px-3 py-2.5"
        >
          <Text class="font-mono text-[12px] leading-[18px] text-fg-3">Loading…</Text>
        </View>
      </If>
      <ImageLightbox
        open={lightbox.current() != null}
        src={lightbox.current()?.src ?? null}
        caption={lightbox.current()?.caption ?? ""}
        testID="activity-lightbox"
        onClose={lightbox.close}
      />
    </View>
  );
}
