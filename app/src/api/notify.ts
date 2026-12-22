import type { NoticeKindDto, NotifyEventDto } from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/** Which events of this daemon notify (`get_notify_settings`). */
export async function getNotifySettings(client: DaemonClient): Promise<readonly NotifyEventDto[]> {
  const outcome = await client.request({ type: "get_notify_settings" });
  return expectOutput(outcome, "notify_settings", "get_notify_settings").events;
}

/** Switches one event kind of this daemon (`set_notify_event`). */
export async function setNotifyEvent(
  client: DaemonClient,
  kind: NoticeKindDto,
  enabled: boolean,
): Promise<readonly NotifyEventDto[]> {
  const outcome = await client.request({ type: "set_notify_event", kind, enabled });
  return expectOutput(outcome, "notify_settings", "set_notify_event").events;
}
