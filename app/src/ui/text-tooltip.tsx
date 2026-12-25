import { Text } from "nsh";
import { Tooltip } from "nsh/base";

/**
 * Hover hint holding plain text, for an element's `tooltip` prop (which takes an element).
 * Returns undefined for no text, so callers can pass an optional string through.
 */
export function textTooltip(text: string | undefined) {
  if (text == null || text === "") {
    return undefined;
  }
  return (
    <Tooltip
      placement="bottom"
      class="rounded-(--radius-sm) bg-popover px-2 py-1 border border-border shadow-sm max-w-[280px]"
    >
      <Text class="text-[12px] text-popover-foreground">{text}</Text>
    </Tooltip>
  );
}
