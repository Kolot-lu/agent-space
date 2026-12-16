import { Text, View } from "nsh";
import { Icon } from "../icons";
import { IconButton } from "../icon-button";
import type { LongPasteChip } from "./value";

export type LongPasteChipViewProps = {
  readonly paste: LongPasteChip;
  readonly testID: string;
  readonly onToggle: () => void;
  readonly onRemove: () => void;
};

/**
 * Collapsible “Pasted N lines” chip (design states longPaste / longPasteOpen).
 */
export function LongPasteChipView(props: LongPasteChipViewProps) {
  const paste = () => props.paste;
  return (
    <View
      testID={props.testID}
      class="rounded-(--radius-panel) border border-border bg-surface overflow-hidden"
    >
      <View class="flex-row items-center gap-2 bg-surface-2 px-2 py-1.5">
        <IconButton
          testID={`${props.testID}-toggle`}
          icon={paste().open ? "chev-down" : "chev-right"}
          accessibilityLabel={
            paste().open ? "Collapse pasted text" : "Expand pasted text"
          }
          variant="ghost"
          size="sm"
          onPress={props.onToggle}
        />
        <Icon name="list" size={12} color="fg-2" decorative />
        <Text
          testID={`${props.testID}-label`}
          class="text-[12.5px] font-medium text-foreground"
        >
          {`Pasted ${paste().lineCount} lines`}
        </Text>
        <Text class="flex-1 text-[11px] text-fg-3">log · sent as a fenced block</Text>
        <IconButton
          testID={`${props.testID}-remove`}
          icon="x"
          accessibilityLabel="Remove pasted text"
          variant="ghost"
          size="sm"
          onPress={props.onRemove}
        />
      </View>
      <If when={paste().open}>
        <Text
          testID={`${props.testID}-preview`}
          class="max-h-[120px] overflow-hidden px-2 py-1.5 font-mono text-[11px] leading-[16px] text-fg-2"
        >
          {previewText(paste().text)}
        </Text>
      </If>
    </View>
  );
}

function previewText(text: string): string {
  const lines = text.replace(/\r\n/g, "\n").replace(/\r/g, "\n").split("\n");
  if (lines.length <= 6) {
    return text;
  }
  return `${lines.slice(0, 5).join("\n")}\n… ${lines.length - 5} more lines`;
}
