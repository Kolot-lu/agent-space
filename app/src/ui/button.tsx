import type { JSX } from "nsh";
import { Text } from "nsh";
import { Button as NshButton } from "nsh/base";
import { Icon, type IconColorToken, type IconName } from "./icons";

export type ButtonVariant = "default" | "primary" | "danger" | "dangerOutline" | "ghost";
export type ButtonSize = "default" | "sm";

export type ButtonProps = {
  readonly label: string;
  readonly onPress?: () => void;
  readonly disabled?: boolean;
  readonly busy?: boolean;
  readonly variant?: ButtonVariant;
  readonly size?: ButtonSize;
  readonly testID?: string;
  readonly accessibilityLabel?: string;
  readonly class?: string;
  readonly children?: JSX.Element;
  readonly icon?: IconName;
};

const VARIANT_CLASS: Record<ButtonVariant, string> = {
  default:
    "border border-border bg-card text-foreground hover:bg-surface-2 active:bg-surface-3 shadow-sm",
  primary:
    "border border-transparent bg-primary text-primary-foreground active:bg-primary/90",
  danger:
    "border border-transparent bg-destructive-solid text-destructive-foreground active:opacity-90",
  dangerOutline: "border border-border bg-card text-destructive hover:bg-destructive-soft",
  ghost:
    "border border-transparent bg-transparent text-muted-foreground shadow-none hover:bg-surface-3 hover:text-foreground",
};

const SIZE_CLASS: Record<ButtonSize, string> = {
  default: "h-(--control-h) px-2.5 rounded-(--radius) text-[13px]",
  sm: "h-(--control-h-sm) px-2 rounded-(--radius-sm) text-[12px]",
};

const LABEL_CLASS: Record<ButtonVariant, string> = {
  default: "text-foreground",
  primary: "text-primary-foreground",
  danger: "text-destructive-foreground",
  dangerOutline: "text-destructive",
  ghost: "text-muted-foreground",
};

/** Stroke color token for an icon sitting on this button variant. */
export const BUTTON_ICON_COLOR: Record<ButtonVariant, IconColorToken> = {
  default: "foreground",
  primary: "primary-foreground",
  danger: "destructive-foreground",
  dangerOutline: "destructive",
  ghost: "muted-foreground",
};

/**
 * Text button: 28 px (24 sm), radius from tokens, primary / danger / ghost variants.
 */
export function Button(props: ButtonProps) {
  const variant = props.variant ?? "default";
  const size = props.size ?? "default";
  const className = [
    "flex-row items-center justify-center gap-1.5 self-start",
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
      accessibilityLabel={props.accessibilityLabel ?? props.label}
      testID={props.testID}
      class={className}
    >
      {props.children}
      <If when={props.icon}>
        {(iconName) => (
          <Icon
            name={iconName()}
            size={size === "sm" ? 12 : 14}
            color={BUTTON_ICON_COLOR[variant]}
            decorative
          />
        )}
      </If>
      <Text class={`text-[13px] font-normal ${LABEL_CLASS[variant]}`}>{props.label}</Text>
    </NshButton>
  );
}
