import { signal } from "nsh";
import { errorMessage, getNotifySettings, setNotifyEvent } from "../../../api";
import type { NoticeKindDto, NotifyEventDto } from "../../../generated";
import type { NotifySettingsHost } from "./model";

/** Event switches of the selected daemon. */
export function createNotifyEventsController(host: NotifySettingsHost) {
  const events = signal<readonly NotifyEventDto[]>([]);
  const loading = signal(true);
  const error = signal<string | null>(null);
  let seen = 0;

  async function reload(): Promise<void> {
    const ticket = ++seen;
    const client = host.clientOf(host.eventsDevice().id);
    if (client == null) {
      loading.set(false);
      error.set("This device is not connected");
      return;
    }
    loading.set(true);
    try {
      const next = await getNotifySettings(client);
      if (ticket === seen) {
        events.set(next);
        error.set(null);
      }
    } catch (caught) {
      if (ticket === seen) {
        error.set(errorMessage(caught));
      }
    } finally {
      if (ticket === seen) {
        loading.set(false);
      }
    }
  }

  const isOn = (kind: NoticeKindDto): boolean =>
    events().find((item) => item.kind === kind)?.enabled ?? false;

  async function set(kind: NoticeKindDto, enabled: boolean): Promise<void> {
    const client = host.clientOf(host.eventsDevice().id);
    if (client == null) {
      return;
    }
    try {
      events.set(await setNotifyEvent(client, kind, enabled));
      error.set(null);
    } catch (caught) {
      error.set(errorMessage(caught));
    }
  }

  return { events, loading, error, reload, isOn, set };
}

export type NotifyEventsController = ReturnType<typeof createNotifyEventsController>;
