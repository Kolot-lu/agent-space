import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import { Icon } from "../icons";
import { splitMatch, type SuggestionItem } from "./suggestion-items";
import type { SuggestionView } from "./suggestions";

export type SuggestionPopupProps = {
  readonly testID: string;
  readonly view: SuggestionView | null;
  readonly onPick: (index: number) => void;
  readonly onHighlight: (index: number) => void;
};

type Row =
  | { readonly type: "header"; readonly id: string; readonly text: string }
  | {
      readonly type: "item";
      readonly id: string;
      readonly item: SuggestionItem;
      readonly index: number;
    };

const HEADERS: Record<SuggestionItem["kind"], string> = {
  agent: "Agents",
  file: "Files",
  command: "Skills",
};

function rowsOf(items: readonly SuggestionItem[]): Row[] {
  const rows: Row[] = [];
  let last: SuggestionItem["kind"] | null = null;
  items.forEach((item, index) => {
    if (item.kind !== last) {
      last = item.kind;
      rows.push({ type: "header", id: `h:${item.kind}`, text: HEADERS[item.kind] });
    }
    rows.push({ type: "item", id: item.id, item, index });
  });
  return rows;
}

/**
 * Popup above the composer card for the `@` and `/` suggestions: grouped rows,
 * matched text in bold, a key hint underneath.
 */
export function SuggestionPopup(props: SuggestionPopupProps) {
  const shown = () => {
    const view = props.view;
    return view != null && (view.items.length > 0 || view.loading);
  };
  return (
    <If when={shown()}>
      <View
        testID={`${props.testID}-suggestions`}
        accessibilityLabel={
          props.view?.kind === "command" ? "Skills" : "Mention an agent or file"
        }
        class="absolute left-0 right-0 bottom-full mb-1.5 z-20 rounded-(--radius) border border-border bg-popover p-1 shadow-sm"
      >
        <Each of={rowsOf(props.view?.items ?? [])} key={(row: Row) => row.id}>
          {(row) => (
            <If
              when={row().type === "item"}
              else={
                <Text class="px-2 pt-1.5 pb-0.5 text-[11px] leading-[14px] font-medium text-fg-3">
                  {row().type === "header" ? (row() as { text: string }).text : ""}
                </Text>
              }
            >
              <SuggestionRow
                testID={props.testID}
                row={row() as Extract<Row, { type: "item" }>}
                query={props.view?.query ?? ""}
                selected={
                  (row() as Extract<Row, { type: "item" }>).index ===
                  props.view?.selected
                }
                onPick={props.onPick}
                onHighlight={props.onHighlight}
              />
            </If>
          )}
        </Each>
        <If when={props.view?.loading === true && props.view.items.length === 0}>
          <Text class="px-2 py-1.5 text-[12px] leading-[16px] text-fg-3">
            Searching files…
          </Text>
        </If>
        <Text class="px-2 pt-1 pb-0.5 text-[11px] leading-[14px] text-fg-3">
          ↑↓ to move · Enter to insert · Esc to close
        </Text>
      </View>
    </If>
  );
}

function SuggestionRow(props: {
  readonly testID: string;
  readonly row: Extract<Row, { type: "item" }>;
  readonly query: string;
  readonly selected: boolean;
  readonly onPick: (index: number) => void;
  readonly onHighlight: (index: number) => void;
}) {
  const parts = () => splitMatch(props.row.item.label, props.query);
  const trigger = () => (props.row.item.kind === "command" ? "/" : "@");
  return (
    <NshButton
      testID={`${props.testID}-suggestion-${props.row.index}`}
      accessibilityLabel={props.row.item.label}
      onPress={() => props.onPick(props.row.index)}
      onMouseEnter={() => props.onHighlight(props.row.index)}
      class={`flex-row items-center gap-2 rounded-(--radius-sm) px-2 py-1.5 ${
        props.selected ? "bg-accent-soft" : ""
      }`}
    >
      <If when={props.row.item.kind === "file"}>
        <Icon name="file" size={12} color="fg-3" decorative />
      </If>
      <Text class="flex-1 min-w-0 truncate font-mono text-[12px] leading-[16px] text-popover-foreground">
        {trigger() === "/" ? "/" : props.row.item.kind === "agent" ? "@" : ""}
        {parts().before}
        <Text class="font-semibold">{parts().match}</Text>
        {parts().after}
      </Text>
      <If when={props.row.item.detail != null && props.row.item.detail !== ""}>
        <Text class="flex-none max-w-[55%] truncate text-[11px] leading-[14px] text-fg-3">
          {props.row.item.detail}
        </Text>
      </If>
    </NshButton>
  );
}
