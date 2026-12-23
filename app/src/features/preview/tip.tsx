import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { Tooltip } from "nsh/base";

/** Wraps `children` so hovering shows `text`; with no text it is just the children. */
export function Tip(props: {
  readonly text?: string;
  readonly children?: JSX.Element;
}) {
  return (
    <View
      tooltip={
        props.text != null && props.text !== "" ? (
          <Tooltip
            placement="bottom"
            class="rounded-(--radius-sm) bg-popover px-2 py-1 border border-border shadow-sm max-w-[280px]"
          >
            <Text class="text-[12px] text-popover-foreground">{props.text}</Text>
          </Tooltip>
        ) : undefined
      }
    >
      {props.children}
    </View>
  );
}
