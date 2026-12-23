import type { IconColorToken, IconName } from "./icons";

/**
 * Typed design tokens mirrored from workspace `design/tokens.json`.
 * Colors live in `theme.json` (nsh theme); this module owns status mapping,
 * labels, spacing and sizes for primitives.
 */

/** UI status kinds used by Badge / status pills (design `status` keys). */
export type StatusKind =
  | "running"
  | "idle"
  | "waiting"
  | "permission"
  | "paused"
  | "failed"
  | "done"
  | "queued"
  | "asleep"
  | "todo"
  | "review";

export type StatusToken = {
  readonly kind: StatusKind;
  readonly label: string;
  /** Vendored icon name from the design status map. */
  readonly icon: IconName;
  /** Theme color token for the status foreground. */
  readonly colorToken: IconColorToken;
  /** Theme color token for the status tint background. */
  readonly bgToken: string;
  readonly className: string;
  /** Classes of the small status dot (filled, or a ring for asleep). */
  readonly dotClass: string;
};

const STATUS_TOKENS: Record<StatusKind, StatusToken> = {
  running: {
    kind: "running",
    label: "Running",
    icon: "activity",
    colorToken: "s-run",
    bgToken: "s-run-bg",
    className: "text-s-run bg-s-run-bg",
    dotClass: "bg-s-run",
  },
  idle: {
    kind: "idle",
    label: "Idle",
    icon: "moon",
    colorToken: "s-idle",
    bgToken: "s-idle-bg",
    className: "text-s-idle bg-s-idle-bg",
    dotClass: "bg-s-idle",
  },
  waiting: {
    kind: "waiting",
    label: "Waiting",
    icon: "hourglass",
    colorToken: "s-wait",
    bgToken: "s-wait-bg",
    className: "text-s-wait bg-s-wait-bg",
    dotClass: "bg-s-wait",
  },
  permission: {
    kind: "permission",
    label: "Permission",
    icon: "shield",
    colorToken: "s-perm",
    bgToken: "s-perm-bg",
    className: "text-s-perm bg-s-perm-bg",
    dotClass: "bg-s-perm",
  },
  paused: {
    kind: "paused",
    label: "Paused",
    icon: "pause",
    colorToken: "s-pause",
    bgToken: "s-pause-bg",
    className: "text-s-pause bg-s-pause-bg",
    dotClass: "bg-s-pause",
  },
  failed: {
    kind: "failed",
    label: "Failed",
    icon: "x-circle",
    colorToken: "s-fail",
    bgToken: "s-fail-bg",
    className: "text-s-fail bg-s-fail-bg",
    dotClass: "bg-s-fail",
  },
  done: {
    kind: "done",
    label: "Done",
    icon: "check-circle",
    colorToken: "s-done",
    bgToken: "s-done-bg",
    className: "text-s-done bg-s-done-bg",
    dotClass: "bg-s-done",
  },
  queued: {
    kind: "queued",
    label: "Queued",
    icon: "list",
    colorToken: "s-queue",
    bgToken: "s-queue-bg",
    className: "text-s-queue bg-s-queue-bg",
    dotClass: "bg-s-queue",
  },
  asleep: {
    kind: "asleep",
    label: "Asleep",
    icon: "moon",
    colorToken: "s-idle",
    bgToken: "s-idle-bg",
    className: "text-s-idle bg-s-idle-bg",
    dotClass: "bg-transparent border-[1.5px] border-s-idle",
  },
  todo: {
    kind: "todo",
    label: "Todo",
    icon: "circle",
    colorToken: "s-idle",
    bgToken: "s-idle-bg",
    className: "text-s-idle bg-s-idle-bg",
    dotClass: "bg-s-idle",
  },
  review: {
    kind: "review",
    label: "Review",
    icon: "eye",
    colorToken: "s-wait",
    bgToken: "s-wait-bg",
    className: "text-s-wait bg-s-wait-bg",
    dotClass: "bg-s-wait",
  },
};

/** All status kinds in display order. */
export const STATUS_KINDS: readonly StatusKind[] = [
  "running",
  "idle",
  "waiting",
  "permission",
  "paused",
  "failed",
  "done",
  "queued",
  "asleep",
  "todo",
  "review",
];

/** Resolve status presentation tokens. */
export function statusToken(kind: StatusKind): StatusToken {
  return STATUS_TOKENS[kind];
}

/** Spacing scale from design tokens (points). */
export const spacing = {
  1: 4,
  2: 8,
  3: 12,
  4: 16,
  5: 20,
  6: 24,
  8: 32,
} as const;

/** Control and shell sizes from design tokens (points). */
export const sizes = {
  control: 28,
  controlSmall: 24,
  statusPill: 20,
  chip: 20,
  topBar: 52,
  sidebar: 232,
  border: 0.5,
} as const;

/** Type scale: [size, lineHeight, weight]. */
export const typeScale = {
  title: { size: 20, lineHeight: 26, weight: "600" as const },
  headline: { size: 15, lineHeight: 20, weight: "600" as const },
  bodyStrong: { size: 13, lineHeight: 18, weight: "600" as const },
  body: { size: 13, lineHeight: 18, weight: "400" as const },
  small: { size: 12, lineHeight: 16, weight: "400" as const },
  caption: { size: 11, lineHeight: 14, weight: "600" as const },
  mono: { size: 12, lineHeight: 17, weight: "400" as const },
} as const;
