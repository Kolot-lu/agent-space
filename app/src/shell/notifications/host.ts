import { signal, untracked } from "nsh";
import type { Event, NoticeDto } from "../../generated";
import type { DeviceRegistry } from "../devices/registry";
import { createOsPrefs } from "./os-prefs";
import { noticeId, parseNoticeId, type NoticeTarget } from "./notice-id";
import type { NotificationPermission, NotificationsPort, StoragePort } from "./ports";

const OFFLINE_AFTER_MS = 10 * 60_000;
const TICK_MS = 60_000;
/** Set once the offer to turn notifications on was answered, either way. */
const HINT_KEY = "notifications.hint.answered";

export type NotifyHostOptions = {
  readonly notifications: NotificationsPort;
  readonly storage: StoragePort;
  /** True while the app window is in front. */
  readonly focused: () => boolean;
  readonly registry: () => DeviceRegistry;
  /** Opens the item a pressed notification points at. */
  readonly onOpen: (target: NoticeTarget) => void;
  readonly now?: () => number;
};

/**
 * Shows OS notifications for notices pushed by every connected device. Asks for the
 * permission only through [`requestPermission`], which the UI calls from a user action.
 */
export function createNotifyHost(options: NotifyHostOptions) {
  const prefs = createOsPrefs(options.storage);
  const permission = signal<NotificationPermission>("default");
  const watched = new Map<string, { client: unknown; stop: () => void }>();
  const offlineSent = new Set<string>();
  const now = options.now ?? Date.now;
  let started = false;
  let timer: ReturnType<typeof setInterval> | null = null;
  let stopPress: (() => void) | null = null;
  /** `null` until both the stored answer and the permission were read. */
  const hintAnswered = signal<boolean | null>(null);

  async function refreshPermission(): Promise<NotificationPermission> {
    permission.set(await options.notifications.permission());
    return permission();
  }

  async function requestPermission(): Promise<NotificationPermission> {
    permission.set(await options.notifications.requestPermission());
    return permission();
  }

  /** Offer to turn notifications on: only while the system can still ask, and only once. */
  function offersToTurnOn(): boolean {
    return hintAnswered() === false && permission() === "default";
  }

  /** Call from the press itself: the system asks only after a user action. */
  function answerHint(turnOn: boolean): void {
    hintAnswered.set(true);
    if (turnOn) {
      void requestPermission();
    }
    void options.storage.setItem(HINT_KEY, "1").catch(() => undefined);
  }

  /** The number of things that wait for the user, on the app's icon. */
  function showWaiting(count: number): void {
    void options.notifications.setBadge(count);
  }

  /** The gates every OS notification passes: switch, permission, window not in front. */
  function mayShow(device: string): boolean {
    return prefs.isOn(device) && permission() === "granted" && !options.focused();
  }

  function present(device: string, notice: NoticeDto): void {
    const entry = options.registry().entry(device);
    if (entry == null || !mayShow(device)) {
      return;
    }
    const target: NoticeTarget = {
      device,
      project: notice.project,
      agent: notice.agent ?? null,
      questionId: notice.question ?? null,
    };
    void options.notifications.show({
      id: noticeId(notice.id, target),
      title: entry.local ? notice.title : `${entry.name}: ${notice.title}`,
      body: notice.body,
    });
  }

  /** Follows the open clients of the registry. Call after devices or links change. */
  function sync(): void {
    const registry = options.registry();
    for (const [id, found] of [...watched]) {
      if (registry.client(id) !== found.client) {
        found.stop();
        watched.delete(id);
      }
    }
    for (const entry of registry.entries()) {
      const client = registry.client(entry.id);
      if (client == null || watched.has(entry.id)) {
        continue;
      }
      const stop = client.subscribe((event: Event) => {
        if (event.type === "notice_raised") {
          present(entry.id, event);
        }
      });
      watched.set(entry.id, { client, stop });
    }
  }

  /** Notifies once per offline episode that lasts longer than ten minutes. */
  function tick(): void {
    for (const entry of options.registry().entries()) {
      const key = `${entry.id}:${entry.offlineSince}`;
      if (entry.state !== "offline" || entry.offlineSince == null) {
        for (const sent of [...offlineSent]) {
          if (sent.startsWith(`${entry.id}:`)) {
            offlineSent.delete(sent);
          }
        }
        continue;
      }
      if (offlineSent.has(key) || now() - entry.offlineSince < OFFLINE_AFTER_MS) {
        continue;
      }
      offlineSent.add(key);
      if (prefs.offlineOn() && mayShow(entry.id)) {
        void options.notifications.show({
          id: noticeId(`offline-${entry.id}`, { device: entry.id, project: "", agent: null }),
          title: `${entry.name} is offline`,
          body: "No connection for more than 10 minutes",
        });
      }
    }
  }

  /** Loads switches and the permission state; never prompts. Idempotent. */
  async function start(): Promise<void> {
    if (started) {
      return;
    }
    started = true;
    const [, , answered] = await Promise.all([
      prefs.load(),
      refreshPermission(),
      options.storage.getItem(HINT_KEY).catch(() => null),
    ]);
    hintAnswered.set(untracked(() => hintAnswered()) === true || answered != null);
    stopPress = options.notifications.onPress(({ id }) => {
      const target = parseNoticeId(id);
      if (target != null) {
        options.onOpen(target);
      }
    });
    timer = setInterval(tick, TICK_MS);
    sync();
  }

  function dispose(): void {
    watched.forEach((found) => found.stop());
    watched.clear();
    stopPress?.();
    if (timer != null) {
      clearInterval(timer);
    }
  }

  return {
    prefs,
    permission,
    requestPermission,
    refreshPermission,
    offersToTurnOn,
    answerHint,
    showWaiting,
    start,
    sync,
    tick,
    dispose,
  };
}

export type NotifyHost = ReturnType<typeof createNotifyHost>;
