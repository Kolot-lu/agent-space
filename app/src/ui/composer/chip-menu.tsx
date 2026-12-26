import { Scroll, Text, View, signal, windowSize, type JSX, type ScrollRef } from "nsh";
import { Button as NshButton, Popover } from "nsh/base";

import {
  CHIP_MENU_MAX_HEIGHT,
  chipMenuMaxHeight,
  chipMenuNextIndex,
  chipMenuRevealOffset,
  chipMenuViewportHeight,
} from "./chip-menu-layout";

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
 * The menu is capped to the room next to the chip and scrolls; arrow keys move the active
 * option and keep it in view. Options are `<testID>-option-<value>` inside `<testID>-list`.
 */
export function ChipMenu(props: ChipMenuProps) {
  const open = signal(false);
  const maxHeight = signal(CHIP_MENU_MAX_HEIGHT);
  const active = signal(0);
  const scrollY = signal(0);
  let scroller!: ScrollRef;
  const viewport = () => chipMenuViewportHeight(props.options, maxHeight());
  function moveActive(key: string): void {
    if (key === "Enter") {
      const option = props.options[active()];
      if (option != null) {
        pick(option.value);
      }
      return;
    }
    const next = chipMenuNextIndex(key, active(), props.options.length);
    if (next == null) {
      return;
    }
    active.set(next);
    const offset = chipMenuRevealOffset(props.options, next, scrollY(), viewport());
    if (offset != null) {
      scrollY.set(offset);
      scroller.scrollTo({ y: offset, animated: false });
    }
  }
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
        onPosition={(event) =>
          maxHeight.set(
            chipMenuMaxHeight(
              event.available.height,
              { y: event.bounds.origin.y, height: event.bounds.size.height },
              windowSize().height,
            ),
          )
        }
        onOpen={() => {
          const selected = props.options.findIndex((option) => option.value === props.value);
          active.set(Math.max(0, selected));
          maxHeight.set(CHIP_MENU_MAX_HEIGHT);
          scrollY.set(0);
        }}
        popupStyle={{ maxHeight: maxHeight() }}
        popupClass={`${props.minWidth ?? "min-w-[240px]"} rounded-(--radius) border border-border bg-popover p-1 shadow-sm transition-opacity duration-150 ease-out`}
        popupStartingClass="opacity-0"
        popupEndingClass="opacity-0"
        trigger={props.trigger(open())}
      >
        <If when={open()}>
          <Scroll
            ref={scroller}
            testID={`${props.testID}-scroll`}
            style={{ height: viewport() }}
            class="w-full"
            onScroll={(event) => scrollY.set(event.offset.y)}
          >
          <View
            testID={`${props.testID}-list`}
            class="gap-0.5"
            focusable
            captureKeys={["ArrowDown", "ArrowUp", "Enter", "Home", "End"]}
            onKeyDown={(event) => moveActive(event.key)}
          >
            <Each of={[...props.options]} key={(option) => option.value}>
              {(option) => (
                <NshButton
                  testID={`${props.testID}-option-${option().value}`}
                  accessibilityLabel={option().label}
                  selected={option().value === props.value}
                  class={`rounded-(--radius-sm) px-2 py-1.5 gap-0.5 hover:bg-accent-soft selected:bg-accent-soft ${
                    props.options[active()]?.value === option().value ? "bg-accent-soft" : ""
                  }`}
                  onPress={() => pick(option().value)}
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
          </Scroll>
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
