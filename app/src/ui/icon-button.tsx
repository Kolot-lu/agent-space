import type { JSX } from "nsh";
import { Text } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { ButtonSize, ButtonVariant } from "./button";

export type IconButtonProps = {
  /** Accessible name — required for icon-only controls. */
  readonly accessibilityLabel: string;
  readonly onPress?: () => void;
  readonly disabled?: boolean;
  readonly busy?: boolean;
  readonly variant?: ButtonVariant;
  readonly size?: ButtonSize;
  readonly testID?: string;
  readonly class?: string;
  /** Icon content; defaults to a middle-dot placeholder. */
  readonly children?: JSX.Element;
  /** Plain glyph when no children are passed. */
  readonly glyph?: string;
};

const VARIANT_CLASS: Record<ButtonVariant, string> = {
  default: "border border-border bg-card hover:bg-surface-2 active:bg-surface-3 shadow-sm",
  primary: "border border-transparent bg-primary active:bg-primary/90",
  danger: "border border-transparent bg-destructive-solid active:opacity-90",
  dangerOutline: "border border-border bg-card hover:bg-destructive-soft",
  ghost: "border border-transparent bg-transparent shadow-none hover:bg-surface-3",
};

const SIZE_CLASS: Record<ButtonSize, string> = {
  default: "size-(--control-h) rounded-(--radius)",
  sm: "size-(--control-h-sm) rounded-(--radius-sm)",
};

const GLYPH_CLASS: Record<ButtonVariant, string> = {
  default: "text-foreground",
  primary: "text-primary-foreground",
  danger: "text-destructive-foreground",
  dangerOutline: "text-destructive",
  ghost: "text-muted-foreground",
};

/**
 * Square icon-only button; always needs an accessibility label.
 */
export function IconButton(props: IconButtonProps) {
  const variant = props.variant ?? "default";
  const size = props.size ?? "default";
  const className = [
    "items-center justify-center self-start p-0",
    SIZE_CLASS[size],
    VARIANT_CLASS[variant],
    "disabled:opacity-50",
    props.class ?? "",
  ].join(" ");
  return (
    <NshButton
      onPress={props.onPress}
      disabled={props.disabled}
      busy={props.busy}
      accessibilityLabel={props.accessibilityLabel}
      hitSlop={8}
      testID={props.testID}
      class={className}
    >
      {props.children ?? (
        <Text class={`text-[13px] ${GLYPH_CLASS[variant]}`}>{props.glyph ?? "·"}</Text>
      )}
    </NshButton>
  );
}
