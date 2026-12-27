import { Text, View, cleanup, computed, effect, signal, untracked } from "nsh";
import {
  createAttachmentCache,
  errorMessage,
  tailAllEvents,
  type DaemonClient,
} from "../../api";
import type {
  AgentEvent,
  AgentId,
  Event,
  PermissionRequest,
} from "../../generated";
import { ImageLightbox, LogView } from "../../ui";
import { createActivityLightbox } from "./activity-lightbox";
import { ActivityRow } from "./activity-row";
import { appendLiveEvent, mergeAgentEvents } from "./merge-events";
import {
  buildTranscriptItems,
  visibleTranscriptItems,
  type TranscriptItem,
} from "./transcript";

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
  const events = signal<AgentEvent[]>([]);
  const liveBuffer = signal<AgentEvent[]>([]);
  const historyReady = signal(false);
  const loadError = signal<string | null>(null);
  const expandedOutputIds = signal<ReadonlySet<string>>(new Set());
  // A replaced client gets its own cache and a fresh subscription.
  const shownClient = computed(() => props.client);
  const attachmentCache = computed(() => createAttachmentCache(shownClient()));
  const lightbox = createActivityLightbox();

  // The caller reads the id off the agent, which is a new object after every save.
  const shownAgent = computed(() => props.agentId);

  effect(() => {
    const agentId = shownAgent();
    const client = shownClient();
    const onTurnFinished = untracked(() => props.onTurnFinished);
    let cancelled = false;
    // Reset and load after this run: the effect must not write signals itself.
    queueMicrotask(() => {
      if (cancelled) {
        return;
      }
      events.set([]);
      liveBuffer.set([]);
      historyReady.set(false);
      loadError.set(null);
      expandedOutputIds.set(new Set());
      void load();
    });
    const load = async (): Promise<void> => {
      try {
        const history = await tailAllEvents(client, agentId);
        if (cancelled) {
          return;
        }
        const live = untracked(() => liveBuffer());
        events.set(mergeAgentEvents(history, live));
        liveBuffer.set([]);
        historyReady.set(true);
      } catch (err) {
        if (cancelled) {
          return;
        }
        loadError.set(errorMessage(err));
        historyReady.set(true);
      }
    };

    const unsubscribe = client.subscribe((event: Event) => {
      if (event.type !== "agent_event_appended") {
        return;
      }
      if (event.event.agent_id !== agentId) {
        return;
      }
      if (!untracked(() => historyReady())) {
        liveBuffer.set(appendLiveEvent(untracked(() => liveBuffer()), event.event));
        return;
      }
      events.set(appendLiveEvent(untracked(() => events()), event.event));
      if (event.event.kind.type === "turn_finished") {
        onTurnFinished?.();
      }
    });

    cleanup(() => {
      cancelled = true;
      unsubscribe();
    });
  });

  const rows = (): TranscriptItem[] =>
    visibleTranscriptItems(buildTranscriptItems(events()), props.pending ?? []);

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
      <If when={loadError() != null && loadError() !== ""}>
        <Text
          testID="workspace-activity-error"
          class="text-[12px] leading-[16px] text-destructive"
        >
          {loadError()}
        </Text>
      </If>
      <If when={historyReady()}>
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
      <If when={!historyReady()}>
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
