import { Icon, type IconName } from "./icons";
import {
  BUTTON_ICON_COLOR,
  Pressable,
  pressableIconSize,
  type PressableBaseProps,
} from "./pressable";

export type IconButtonProps = PressableBaseProps & {
  /** Accessible name — required for icon-only controls. */
  readonly accessibilityLabel: string;
  readonly icon: IconName;
};

/**
 * Square icon-only button; always needs an accessibility label.
 */
export function IconButton(props: IconButtonProps) {
  const variant = props.variant ?? "default";
  const size = props.size ?? "default";
  return (
    <Pressable kind="icon" base={props} accessibilityLabel={props.accessibilityLabel} hitSlop={8}>
      <Icon
        name={props.icon}
        size={pressableIconSize(size)}
        color={BUTTON_ICON_COLOR[variant]}
        decorative
      />
    </Pressable>
  );
}
