import type { JSX } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { IconColorToken } from "./icons";

export type ButtonVariant =
  | "default"
  | "primary"
  | "danger"
  | "dangerOutline"
  | "ghost"
  | "link";
export type ButtonSize = "default" | "sm";
export type PressableKind = "label" | "icon";

export type PressableBaseProps = {
  readonly onPress?: () => void;
  readonly disabled?: boolean;
  readonly busy?: boolean;
  readonly variant?: ButtonVariant;
  readonly size?: ButtonSize;
  readonly testID?: string;
  readonly class?: string;
};

export type PressableProps = {
  readonly base: PressableBaseProps;
  readonly kind: PressableKind;
  readonly accessibilityLabel: string;
  readonly hitSlop?: number;
  readonly children?: JSX.Element;
};

/** Solid fills (primary, danger): shadow, brightness on hover/press (never opacity), focus ring. */
const SOLID_STATES =
  "shadow-sm hover:brightness-110 active:brightness-90 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring";

const LABEL_VARIANT_CLASS: Record<ButtonVariant, string> = {
  default:
    "border border-border bg-card text-foreground hover:bg-surface-2 active:bg-surface-3 shadow-sm",
  primary: `border border-transparent bg-primary text-primary-foreground ${SOLID_STATES}`,
  danger: `border border-transparent bg-destructive-solid text-destructive-foreground ${SOLID_STATES}`,
  dangerOutline: "border border-border bg-card text-destructive hover:bg-destructive-soft",
  ghost:
    "border border-transparent bg-transparent text-muted-foreground shadow-none hover:bg-surface-3 hover:text-foreground",
  link:
    "border border-transparent bg-transparent text-accent shadow-none hover:bg-transparent hover:underline active:underline",
};

const ICON_VARIANT_CLASS: Record<ButtonVariant, string> = {
  default: "border border-border bg-card hover:bg-surface-2 active:bg-surface-3 shadow-sm",
  primary: `border border-transparent bg-primary ${SOLID_STATES}`,
  danger: `border border-transparent bg-destructive-solid ${SOLID_STATES}`,
  dangerOutline: "border border-border bg-card hover:bg-destructive-soft",
  ghost: "border border-transparent bg-transparent shadow-none hover:bg-surface-3",
  link: "border border-transparent bg-transparent shadow-none hover:bg-transparent",
};

const LABEL_SIZE_CLASS: Record<ButtonSize, string> = {
  default: "h-(--control-h) px-2.5 rounded-(--radius) text-[13px]",
  sm: "h-(--control-h-sm) px-2 rounded-(--radius-sm) text-[12px]",
};

const ICON_SIZE_CLASS: Record<ButtonSize, string> = {
  default: "size-(--control-h) rounded-(--radius)",
  sm: "size-(--control-h-sm) rounded-(--radius-sm)",
};

export function pressableIconSize(size: ButtonSize): 12 | 14 {
  return size === "sm" ? 12 : 14;
}

/** Stroke color token for an icon sitting on this button variant. */
export const BUTTON_ICON_COLOR: Record<ButtonVariant, IconColorToken> = {
  default: "foreground",
  primary: "primary-foreground",
  danger: "destructive-foreground",
  dangerOutline: "destructive",
  ghost: "muted-foreground",
  link: "accent",
};

/**
 * Shared classes for labelled and icon-only pressables.
 */
export function pressableClass(
  variant: ButtonVariant,
  size: ButtonSize,
  kind: PressableKind,
  extraClass: string = "",
): string {
  const layout =
    kind === "icon"
      ? "items-center justify-center self-start p-0"
      : "flex-row items-center justify-center gap-1.5 self-start";
  const sizeClass = kind === "icon" ? ICON_SIZE_CLASS[size] : LABEL_SIZE_CLASS[size];
  const variantClass = kind === "icon" ? ICON_VARIANT_CLASS[variant] : LABEL_VARIANT_CLASS[variant];
  // Disabled: muted fill + no brightness/opacity wash so it cannot be confused with enabled primary.
  return [
    layout,
    sizeClass,
    variantClass,
    "disabled:bg-muted disabled:border-border disabled:text-muted-foreground disabled:opacity-100 disabled:shadow-none disabled:brightness-100 disabled:hover:brightness-100 disabled:active:brightness-100",
    extraClass,
  ].join(" ");
}

/**
 * nsh/base Button with shared variant, size and press wiring.
 * Reads `base` fields in JSX so disabled/busy stay reactive.
 */
export function Pressable(props: PressableProps) {
  return (
    <NshButton
      onPress={props.base.onPress}
      disabled={props.base.disabled}
      busy={props.base.busy}
      accessibilityLabel={props.accessibilityLabel}
      hitSlop={props.hitSlop}
      testID={props.base.testID}
      class={pressableClass(
        props.base.variant ?? "default",
        props.base.size ?? "default",
        props.kind,
        props.base.class ?? "",
      )}
    >
      {props.children}
    </NshButton>
  );
}
