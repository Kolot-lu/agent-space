import type { PermissionOption, PermissionOptionKind } from "../../generated";
import type { ButtonVariant } from "../../ui";

export type PermissionOptionView = {
  readonly id: string;
  readonly label: string;
  readonly variant: ButtonVariant;
  readonly kind: PermissionOptionKind;
};

const KIND_LABEL: Record<PermissionOptionKind, string> = {
  allow_once: "Allow once",
  allow_always: "Always allow for this agent",
  reject_once: "Deny",
  reject_always: "Deny",
};

const KIND_VARIANT: Record<PermissionOptionKind, ButtonVariant> = {
  allow_once: "primary",
  allow_always: "default",
  reject_once: "dangerOutline",
  reject_always: "dangerOutline",
};

/**
 * Maps a wire option to UI label/variant from {@link PermissionOptionKind}.
 * Uses the option's own `id` (never a hard-coded id).
 */
export function permissionOptionView(
  option: PermissionOption,
): PermissionOptionView {
  return {
    id: option.id,
    label: KIND_LABEL[option.kind] ?? option.label,
    variant: KIND_VARIANT[option.kind] ?? "default",
    kind: option.kind,
  };
}

/**
 * Stable display order: allow once, always allow, then deny kinds.
 */
export function sortPermissionOptions(
  options: readonly PermissionOption[],
): PermissionOption[] {
  const rank: Record<PermissionOptionKind, number> = {
    allow_once: 0,
    allow_always: 1,
    reject_once: 2,
    reject_always: 3,
  };
  return [...options].sort((a, b) => rank[a.kind] - rank[b.kind]);
}
