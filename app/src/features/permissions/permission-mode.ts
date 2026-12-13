import type { PermissionMode } from "../../generated";

export type PermissionModeOption = {
  readonly value: PermissionMode;
  readonly label: string;
  readonly hint: string;
};

/** Default mode when the coordinator does not exist yet. */
export const DEFAULT_PERMISSION_MODE: PermissionMode = "manual";

/**
 * Copy for every {@link PermissionMode}. A `Record` over the union, so a new mode fails to compile
 * until it gets a label and a hint here.
 */
const COPY: Readonly<Record<PermissionMode, Omit<PermissionModeOption, "value">>> = {
  manual: {
    label: "Ask me",
    hint: "Every tool call waits for your answer in Needs you",
  },
  accept_edits: {
    label: "Auto-accept edits",
    hint: "File edits run on their own; everything else asks",
  },
  auto: {
    label: "Full auto",
    hint: "The agent never asks for permission",
  },
};

/** Selector order: from most to least supervised. */
const ORDER: readonly PermissionMode[] = ["manual", "accept_edits", "auto"];

/**
 * Ordered options for the permission-mode selector (Ask me → Full auto).
 */
export const PERMISSION_MODE_OPTIONS: readonly PermissionModeOption[] =
  ORDER.map((value) => ({ value, ...COPY[value] }));

/** Label for a {@link PermissionMode}. */
export function permissionModeLabel(mode: PermissionMode): string {
  return COPY[mode].label;
}

/** Short description for a {@link PermissionMode}. */
export function permissionModeHint(mode: PermissionMode): string {
  return COPY[mode].hint;
}
