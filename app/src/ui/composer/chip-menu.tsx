import { Text, View, signal, type JSX } from "nsh";
import { Button as NshButton, Popover } from "nsh/base";

export type ChipMenuOption = {
  readonly value: string;
  readonly label: string;
  readonly hint?: string;
};

export type ChipMenuProps = {
  readonly testID: string;
  readonly options: readonly ChipMenuOption[];
  readonly value: string;
  readonly onPick: (value: string) => void;
  readonly disabled?: boolean;
  /** Renders the chip that opens the menu. */
  readonly trigger: (open: boolean) => JSX.Element;
  readonly error?: string | null;
  readonly minWidth?: string;
};

/**
 * Composer-toolbar chip that opens a list of options upward, with an inline error after it.
 * Options are `<testID>-option-<value>` inside `<testID>-list`.
 */
export function ChipMenu(props: ChipMenuProps) {
  const open = signal(false);
  const failed = () => props.error != null && props.error !== "";
  function pick(value: string): void {
    open.set(false);
    props.onPick(value);
  }
  return (
    <View class="flex-row items-center gap-1.5 min-w-0">
      <Popover
        open={open()}
        onOpenChange={(event) => {
          if (props.disabled !== true) {
            open.set(event.open);
          }
        }}
        placement="top"
        align="start"
        offset={4}
        margin={8}
        popupClass={`${props.minWidth ?? "min-w-[240px]"} max-h-[320px] rounded-(--radius) border border-border bg-popover p-1 shadow-sm transition-opacity duration-150 ease-out`}
        popupStartingClass="opacity-0"
        popupEndingClass="opacity-0"
        trigger={props.trigger(open())}
      >
        <If when={open()}>
          <View testID={`${props.testID}-list`} class="gap-0.5">
            <Each of={[...props.options]} key={(option) => option.value}>
              {(option) => (
                <NshButton
                  testID={`${props.testID}-option-${option().value}`}
                  accessibilityLabel={option().label}
                  selected={option().value === props.value}
                  onPress={() => pick(option().value)}
                  class="rounded-(--radius-sm) px-2 py-1.5 gap-0.5 hover:bg-accent-soft selected:bg-accent-soft"
                >
                  <Text class="text-[13px] leading-[18px] text-popover-foreground">
                    {option().label}
                  </Text>
                  <If when={option().hint != null && option().hint !== ""}>
                    <Text class="text-[11px] leading-[14px] text-fg-3">{option().hint}</Text>
                  </If>
                </NshButton>
              )}
            </Each>
          </View>
        </If>
      </Popover>
      <If when={failed()}>
        <Text
          testID={`${props.testID}-error`}
          class="min-w-0 truncate text-[11px] leading-[14px] text-destructive"
        >
          {props.error}
        </Text>
      </If>
    </View>
  );
}
