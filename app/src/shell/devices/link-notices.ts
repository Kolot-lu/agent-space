import { cleanup, effect, signal, untracked } from "nsh";
import { linkUp, type DaemonClient } from "../../api";
import type { DeviceEntry } from "./model";

/** A link that is gone only for a moment is not worth a banner. */
export const LOST_AFTER_MS = 2000;

/** One strip about a device that cannot be asked right now. */
export type LinkNotice = {
  readonly id: string;
  readonly text: string;
};

export type LinkNoticesDeps = {
  readonly entries: () => readonly DeviceEntry[];
  readonly clientOf: (device: string) => DaemonClient | null;
  /** The device the open screen works on. */
  readonly active: () => string;
  readonly lostAfterMs?: number;
};

function clock(ms: number): string {
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

/**
 * Which devices to say something about: the offline ones, and those that were connected
 * and have been trying to get back for a while. A first connection is not mentioned.
 */
export function createLinkNotices(deps: LinkNoticesDeps) {
  const lost = signal<ReadonlySet<string>>(new Set());
  const changes = signal(0);
  const wasUp = new Set<string>();
  const timers = new Map<string, ReturnType<typeof setTimeout>>();

  function mark(id: string, gone: boolean): void {
    const next = new Set(untracked(() => lost()));
    if (gone === next.has(id)) {
      return;
    }
    if (gone) {
      next.add(id);
    } else {
      next.delete(id);
    }
    lost.set(next);
  }

  function check(entry: DeviceEntry): void {
    const client = deps.clientOf(entry.id);
    const up = client != null && linkUp(client) && (entry.local || entry.state === "online");
    if (up) {
      wasUp.add(entry.id);
      clearTimeout(timers.get(entry.id));
      timers.delete(entry.id);
      queueMicrotask(() => mark(entry.id, false));
    } else if (wasUp.has(entry.id) && !timers.has(entry.id)) {
      timers.set(
        entry.id,
        setTimeout(() => mark(entry.id, true), deps.lostAfterMs ?? LOST_AFTER_MS),
      );
    }
  }

  effect(() => {
    changes();
    const stops = deps.entries().map((entry) => {
      check(entry);
      return deps.clientOf(entry.id)?.watchStatus?.(() => {
        queueMicrotask(() => changes.set(untracked(() => changes()) + 1));
      });
    });
    cleanup(() => stops.forEach((stop) => stop?.()));
  });
  cleanup(() => timers.forEach((timer) => clearTimeout(timer)));

  return (): LinkNotice[] =>
    deps.entries().flatMap((entry): LinkNotice[] => {
      const offline = !entry.local && entry.state === "offline";
      if (!offline && !lost().has(entry.id)) {
        return [];
      }
      if (entry.id === deps.active()) {
        return [{ id: entry.id, text: `${entry.name} is not connected. Reconnecting…` }];
      }
      if (!offline) {
        return [{ id: entry.id, text: `Reconnecting to ${entry.name}…` }];
      }
      const since = entry.offlineSince == null ? "" : ` since ${clock(entry.offlineSince)}`;
      return [{ id: entry.id, text: `${entry.name} offline${since} · agents there keep working` }];
    });
}
