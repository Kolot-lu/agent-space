import type { NoticeKindDto } from "../../../generated";

export type NotifyDevice = { readonly id: string; readonly name: string };

export type OsPermission = "default" | "granted" | "denied" | "unavailable";

/** What the screen needs from the app shell; the shell's notification host provides it. */
export type NotifySettingsHost = {
  readonly devices: () => readonly NotifyDevice[];
  /** Device whose daemon the Events switches edit (the switcher's device; this one for "All"). */
  readonly eventsDevice: () => NotifyDevice;
  readonly clientOf: (device: string) => import("../../../api").DaemonClient | null;
  readonly permission: () => OsPermission;
  readonly requestPermission: () => Promise<unknown>;
  /** Reads the system's answer again, without asking. */
  readonly refreshPermission: () => Promise<unknown>;
  readonly osOn: (device: string) => boolean;
  readonly setOsOn: (device: string, on: boolean) => void;
  readonly offlineOn: () => boolean;
  readonly setOfflineOn: (on: boolean) => void;
};

export type EventRow = {
  /** `null`: the local "Device offline" row. */
  readonly kind: NoticeKindDto | null;
  readonly title: string;
  readonly help: string;
};

/** Rows in design order, then the three autonomy and budget events. */
export const EVENT_ROWS: readonly EventRow[] = [
  { kind: "needs_input", title: "Needs input", help: "Permission requests and questions" },
  { kind: "task_failed", title: "Task failed", help: "A task ended with a failure" },
  { kind: "phase_done", title: "Phase done", help: "All tasks of a phase merged" },
  { kind: null, title: "Device offline", help: "Longer than 10 minutes" },
  { kind: "task_done", title: "Task done", help: "Every finished task" },
  { kind: "plan_done", title: "Plan done", help: "Every phase of the plan finished" },
  { kind: "autonomy_stopped", title: "Autonomy stopped", help: "Autonomy stopped before the plan finished" },
  { kind: "budget_exceeded", title: "Budget exceeded", help: "A token budget ran out" },
];

/** Copy under the OS channel row for the permission state; null when nothing needs saying. */
export function permissionNote(permission: OsPermission): string | null {
  switch (permission) {
    case "denied":
      return "Not allowed in system settings";
    case "unavailable":
      return "Not available on this system";
    case "default":
      return "Allow notifications to see them outside the app";
    case "granted":
      return null;
  }
}
