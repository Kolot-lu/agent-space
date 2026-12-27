import type { JSX } from "nsh";
import { Text } from "nsh";
import { Icon, type IconName } from "./icons";
import {
  BUTTON_ICON_COLOR,
  Pressable,
  pressableIconSize,
  type ButtonSize,
  type ButtonVariant,
  type PressableBaseProps,
} from "./pressable";

export type { ButtonSize, ButtonVariant };
export { BUTTON_ICON_COLOR };

export type ButtonProps = PressableBaseProps & {
  readonly label: string;
  readonly accessibilityLabel?: string;
  readonly children?: JSX.Element;
  readonly icon?: IconName;
};

const LABEL_CLASS: Record<ButtonVariant, string> = {
  default: "text-foreground",
  primary: "text-primary-foreground",
  danger: "text-destructive-foreground",
  dangerOutline: "text-destructive",
  ghost: "text-muted-foreground",
  link: "text-accent",
};

/**
 * Text button: 28 px (24 sm), radius from tokens, primary / danger / ghost / link variants.
 */
export function Button(props: ButtonProps) {
  // Read on every use: a selectable option changes its variant after it was drawn.
  const variant = (): ButtonVariant => props.variant ?? "default";
  const size = props.size ?? "default";
  const labelClass = () =>
    props.disabled === true ? "text-muted-foreground" : LABEL_CLASS[variant()];
  const iconColor = () =>
    props.disabled === true ? "muted-foreground" : BUTTON_ICON_COLOR[variant()];
  return (
    <Pressable
      kind="label"
      base={props}
      accessibilityLabel={props.accessibilityLabel ?? props.label}
    >
      {props.children}
      <If when={props.icon}>
        {(iconName) => (
          <Icon
            name={iconName()}
            size={pressableIconSize(size)}
            color={iconColor()}
            decorative
          />
        )}
      </If>
      <Text
        class={`${variant() === "link" ? "text-[12px]" : "text-[13px]"} font-normal ${labelClass()}`}
      >
        {props.label}
      </Text>
    </Pressable>
  );
}
