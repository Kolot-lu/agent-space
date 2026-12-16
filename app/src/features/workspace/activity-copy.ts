import { Clipboard } from "nsh";
import { Menu } from "nsh/desktop";
import type { TranscriptItem } from "./transcript";

/**
 * Body copied by "Copy message": raw Markdown for assistant replies, the
 * bubble text for user/thought, tool output alone for tool rows.
 */
export function copyableMessageText(item: TranscriptItem): string {
  switch (item.type) {
    case "message":
    case "user":
    case "thought":
      return item.text;
    case "tool":
      return item.output ?? "";
    case "error":
      return item.message;
    case "started":
      return "Started";
    case "exited":
      return item.exitCode != null ? `Exited · ${item.exitCode}` : "Exited";
    case "plan":
      return `Plan\n${item.entries.map((e) => `[${e.status}] ${e.content}`).join("\n")}`;
    case "permission": {
      const title =
        item.toolTitle != null && item.toolTitle !== ""
          ? item.toolTitle
          : "tool";
      return `Waiting for your approval · ${title}`;
    }
    default: {
      const _exhaustive: never = item;
      return _exhaustive;
    }
  }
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
