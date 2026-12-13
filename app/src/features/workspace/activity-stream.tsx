import { Text, View, cleanup, effect, signal, untracked } from "nsh";
import {
  isNotImplementedError,
  tailEvents,
  type DaemonClient,
} from "../../api";
import type { AgentEvent, AgentId, Event } from "../../generated";
import { LogView } from "../../ui";
import { ActivityRow, buildActivityRows } from "./activity-row";
import { appendLiveEvent, mergeAgentEvents } from "./merge-events";

export type ActivityStreamProps = {
  readonly agentId: AgentId;
  readonly client: DaemonClient;
  /** Called when a turn finishes (e.g. refresh unread). */
  readonly onTurnFinished?: () => void;
};

/**
 * Agent activity timeline: history via `tail_events`, live via subscribe.
 * Live events that arrive before history loads are kept and merged by seq.
 */
export function ActivityStream(props: ActivityStreamProps) {
  const events = signal<AgentEvent[]>([]);
  const liveBuffer = signal<AgentEvent[]>([]);
  const historyReady = signal(false);
  const historyUnavailable = signal(false);
  const loadError = signal<string | null>(null);

  effect(() => {
    const agentId = props.agentId;
    events.set([]);
    liveBuffer.set([]);
    historyReady.set(false);
    historyUnavailable.set(false);
    loadError.set(null);

    let cancelled = false;
    void (async () => {
      try {
        const history = await tailEvents(props.client, agentId, 0);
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
        if (isNotImplementedError(err)) {
          historyUnavailable.set(true);
          const live = untracked(() => liveBuffer());
          events.set(mergeAgentEvents([], live));
          liveBuffer.set([]);
          historyReady.set(true);
          return;
        }
        loadError.set(err instanceof Error ? err.message : String(err));
        historyReady.set(true);
      }
    })();

    const unsubscribe = props.client.subscribe((event: Event) => {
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
        props.onTurnFinished?.();
      }
    });

    cleanup(() => {
      cancelled = true;
      unsubscribe();
    });
  });

  const rows = () => buildActivityRows(events());

  return (
    <View testID="workspace-activity" class="flex-1 min-h-0 px-5 py-3 gap-2">
      <If when={historyUnavailable()}>
        <Text
          testID="workspace-activity-unavailable"
          class="text-[12px] leading-[16px] text-muted-foreground"
        >
          Activity history isn't available from this daemon yet
        </Text>
      </If>
      <If when={loadError() != null && loadError() !== ""}>
        <Text
          testID="workspace-activity-error"
          class="text-[12px] leading-[16px] text-destructive"
        >
          {loadError()}
        </Text>
      </If>
      <LogView
        testID="workspace-activity-log"
        class="flex-1 min-h-0"
        lines={rows()}
        estimatedItemSize={28}
        followEnd
      >
        {(item) => <ActivityRow item={item() as ReturnType<typeof rows>[number]} />}
      </LogView>
    </View>
  );
}
