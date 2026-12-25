import type { JSX } from "nsh";
import { List, Text, View } from "nsh";
import { JumpToLatestButton, createJumpToLatest } from "./jump-to-latest";

export type LogLine = {
  readonly id: string;
  readonly text: string;
  readonly dim?: boolean;
};

export type LogItem = {
  readonly id: string;
};

export type LogViewProps = {
  readonly lines: readonly LogItem[];
  readonly testID?: string;
  readonly class?: string;
  /** Estimated row height for virtualization (mono 12/18 ≈ 18–20). */
  readonly estimatedItemSize?: number;
  /** Follow the end while new lines append (streaming logs). */
  readonly followEnd?: boolean;
  /**
   * Texts in rows select together across the list (Feed / activity). Off for
   * plain logs that should not steal selection gestures.
   */
  readonly selectable?: boolean;
  /** `page` draws on the page background and follows the theme; default is the dark terminal. */
  readonly tone?: "terminal" | "page";
  /** Custom row renderer; defaults to mono `LogLine` text. */
  readonly children?: (item: () => LogItem) => JSX.Element;
};

/**
 * Virtualized terminal-style log (`List` recycling). Dark surface in both themes unless
 * `tone="page"` (chat streams), which follows the theme.
 * Opens at the end when `followEnd` is on; stays there while the user is near
 * the bottom, and keeps visible content stable when they scroll up.
 */
export function LogView(props: LogViewProps) {
  const estimated = props.estimatedItemSize ?? 18;
  const renderItem = props.children ?? defaultLogRow;
  const jump = createJumpToLatest(() => props.lines.length);
  return (
    <View
      testID={props.testID}
      selectable={props.selectable === true}
      class={[
        props.tone === "page" ? "" : "bg-term-bg rounded-(--radius)",
        "overflow-hidden min-h-[80px]",
        props.class ?? "",
      ].join(" ")}
    >
      <List
        each={props.lines}
        keyExtractor={(line) => line.id}
        estimatedItemSize={estimated}
        ref={jump.bindList}
        onScroll={jump.onScroll}
        initialScrollAtEnd={props.followEnd !== false}
        maintainVisibleContentPosition={
          props.followEnd === false
            ? undefined
            : { autoscrollToBottomThreshold: 48 }
        }
        contentClass="px-3 py-2.5"
        class="flex-1"
        empty={
          <View class="px-3 py-2.5">
            <Text
              class={`font-mono text-[12px] leading-[18px] ${props.tone === "page" ? "text-fg-3" : "text-term-dim"}`}
            >
              (empty)
            </Text>
          </View>
        }
      >
        {(line) => renderItem(line)}
      </List>
      <If when={props.followEnd !== false}>
        <JumpToLatestButton state={jump} testID={jumpTestID(props.testID)} />
      </If>
    </View>
  );
}

function jumpTestID(testID: string | undefined): string {
  return testID == null ? "jump-to-latest" : `${testID}-jump`;
}

function defaultLogRow(item: () => LogItem): JSX.Element {
  return (
    <Text
      class={[
        "font-mono text-[12px] leading-[18px]",
        (item() as LogLine).dim ? "text-term-dim" : "text-term-fg",
      ].join(" ")}
    >
      {() => (item() as LogLine).text ?? ""}
    </Text>
  );
}
