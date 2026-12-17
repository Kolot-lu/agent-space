import { Clipboard } from "nsh";
import { Menu } from "nsh/desktop";
import {
  formatNonToolTranscriptText,
  type TranscriptItem,
} from "./transcript";

/**
 * Body copied by "Copy message": raw Markdown for assistant replies, the
 * bubble text for user/thought, tool output alone for tool rows.
 */
export function copyableMessageText(item: TranscriptItem): string {
  if (item.type === "tool") {
    return item.output ?? "";
  }
  return formatNonToolTranscriptText(item);
}

/**
 * System context menu for every activity text row (replies, user bubble, tools).
 * `Copy` uses the platform role on the current selection; `Copy message`
 * writes {@link copyableMessageText}.
 */
export function popupActivityContextMenu(options: {
  readonly pagePosition: { readonly x: number; readonly y: number };
  readonly messageText: string;
  readonly onSelectAll?: () => void;
}): void {
  void Menu.popup(
    [
      { label: "Copy", role: "copy" },
      {
        label: "Copy message",
        onSelect: () => {
          void Clipboard.writeText(options.messageText);
        },
      },
      options.onSelectAll != null
        ? {
            label: "Select all",
            onSelect: options.onSelectAll,
          }
        : { label: "Select all", role: "selectAll" },
    ],
    options.pagePosition,
  );
}
