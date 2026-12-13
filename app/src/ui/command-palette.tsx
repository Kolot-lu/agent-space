import type { JSX } from "nsh";
import { Text, View } from "nsh";
import {
  Command,
  Dialog,
  type CommandEntry,
  type CommandItem,
} from "nsh/base";

export type CommandPaletteProps = {
  readonly open: boolean;
  readonly items: readonly CommandItem[];
  readonly query?: string;
  readonly onQueryChange?: (query: string) => void;
  /** When false, the app filters `items` itself. */
  readonly filterable?: boolean;
  readonly placeholder?: string;
  readonly accessibilityLabel?: string;
  readonly searchAccessibilityLabel?: string;
  readonly emptyLabel?: string;
  readonly onOpenChange?: (open: boolean) => void;
  readonly onSelect?: (id: string) => void;
  readonly onCancel?: () => void;
  readonly renderItem?: (entry: CommandEntry) => JSX.Element;
  readonly testID?: string;
};

/**
 * Dialog shell around {@link Command}: Cmd+K palette look, app styles only.
 */
export function CommandPalette(props: CommandPaletteProps) {
  const emptyLabel = () => props.emptyLabel ?? "No matches";
  return (
    <Dialog
      open={props.open}
      animation="fade"
      accessibilityLabel={props.accessibilityLabel ?? "Command palette"}
      onOpenChange={({ open }) => props.onOpenChange?.(open)}
      backdropClass="bg-foreground/40"
      class="m-auto mt-[90px] mb-auto w-[580px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm overflow-hidden"
    >
      <View testID={props.testID ?? "command-palette"} class="w-full">
        <Command
          items={[...props.items]}
          query={props.query}
          filterable={props.filterable ?? true}
          placeholder={props.placeholder ?? "Jump to…"}
          accessibilityLabel={props.accessibilityLabel ?? "Command palette"}
          searchAccessibilityLabel={
            props.searchAccessibilityLabel ?? "Search"
          }
          autoFocus
          onQueryChange={({ query }) => props.onQueryChange?.(query)}
          onSelect={({ id }) => props.onSelect?.(id)}
          onCancel={() => {
            props.onCancel?.();
            props.onOpenChange?.(false);
          }}
          class="w-full overflow-hidden bg-card"
          searchBarClass="flex-row items-center gap-2 border-b border-border px-3.5 py-3"
          searchClass="h-7 flex-1 text-[15px] text-foreground placeholder:text-muted-foreground"
          listClass="max-h-[460px] p-1.5"
          groupClass="px-2 pt-1.5 pb-1 text-[11px] font-semibold uppercase tracking-wider text-fg-3"
          separatorClass="-mx-1 my-1 h-px bg-border"
          itemClass="group h-[30px] flex-row items-center rounded-(--radius) px-2 focus:bg-accent-soft hover:bg-surface-2"
          empty={
            <Text
              testID="command-palette-empty"
              class="py-6 text-center text-[13px] text-muted-foreground"
            >
              {emptyLabel()}
            </Text>
          }
          footer={
            <View class="flex-row gap-3.5 px-3.5 py-2 border-t border-border bg-surface-2">
              <Text class="text-[11px] text-muted-foreground">↑ ↓ move</Text>
              <Text class="text-[11px] text-muted-foreground">↵ open</Text>
              <Text class="text-[11px] text-muted-foreground">esc close</Text>
            </View>
          }
          renderItem={props.renderItem}
        />
      </View>
    </Dialog>
  );
}
