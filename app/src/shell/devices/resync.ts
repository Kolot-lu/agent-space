import { tailEvents, type DaemonClient } from "../../api";
import { loadDeviceNeedsYou, type DeviceRef, type NeedsYouItem } from "./needs-you";
import type { SeqTracker } from "./seq-tracker";

export type ResyncResult = {
  /** Events fetched after the last seen seq and replayed to subscribers. */
  readonly events: number;
  readonly needsYou: readonly NeedsYouItem[];
};

/**
 * After a device link comes back: "needs you" items first, then per known agent
 * `tail_events { after_seq: last_seen }`, replayed through the client so open
 * views merge them by seq.
 */
export async function resyncDevice(
  client: DaemonClient,
  device: DeviceRef,
  tracker: SeqTracker,
): Promise<ResyncResult> {
  const needsYou = await loadDeviceNeedsYou(client, device);
  let events = 0;
  for (const agent of tracker.agents()) {
    for (;;) {
      const page = await tailEvents(client, agent, tracker.lastSeen(agent));
      for (const event of page) {
        tracker.observeEvent({ type: "agent_event_appended", event });
        client.inject({ type: "agent_event_appended", event });
      }
      events += page.length;
      if (page.length === 0) {
        break;
      }
    }
  }
  return { events, needsYou };
}
