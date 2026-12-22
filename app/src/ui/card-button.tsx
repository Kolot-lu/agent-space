import type { JSX } from "nsh";
import { Button as NshButton } from "nsh/base";

export type CardButtonProps = {
  readonly onPress: () => void;
  readonly selected?: boolean;
  readonly accessibilityLabel: string;
  readonly testID?: string;
  readonly class?: string;
  readonly children?: JSX.Element;
};

/**
 * Pressable card (design `.card` button): hairline border, a ring while selected,
 * hover wash. Content is laid out by the caller.
 */
export function CardButton(props: CardButtonProps) {
  return (
    <NshButton
      onPress={props.onPress}
      selected={props.selected}
      accessibilityLabel={props.accessibilityLabel}
      testID={props.testID}
      class={[
        "p-3 gap-2 rounded-(--radius-panel) bg-card border border-border shadow-sm",
        "hover:bg-surface-2 active:bg-surface-3 selected:border-primary selected:ring-2 selected:ring-primary",
        "focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring",
        props.class ?? "",
      ].join(" ")}
    >
      {props.children}
    </NshButton>
  );
}
