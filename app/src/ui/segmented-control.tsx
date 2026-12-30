import { Text, View } from "nsh";
import { Toggle, ToggleGroup, Tooltip } from "nsh/base";
import { Icon, type IconName } from "./icons";

export type SegmentedOption<T extends string> = {
  readonly value: T;
  readonly label: string;
  readonly hint?: string;
  readonly icon?: IconName;
  /** Small count pill after the label; hidden when 0 or absent. */
  readonly badge?: number;
};

export type SegmentedControlProps<T extends string> = {
  readonly options: readonly SegmentedOption<T>[];
  readonly value: T;
  readonly onChange: (value: T) => void;
  readonly disabled?: boolean;
  readonly busy?: boolean;
  readonly accessibilityLabel?: string;
  readonly testID?: string;
  readonly class?: string;
};

/**
 * Compact segmented control (design `.seg`): one selected option at a time.
 */
export function SegmentedControl<T extends string>(
  props: SegmentedControlProps<T>,
) {
  const locked = () => props.disabled === true || props.busy === true;
  return (
    <ToggleGroup
      axis="horizontal"
      disabled={locked()}
      accessibilityLabel={props.accessibilityLabel}
      testID={props.testID}
      class={[
        "flex-row flex-none self-start items-center p-0.5 gap-0.5 rounded-[7px] bg-surface-3",
        props.class ?? "",
      ].join(" ")}
    >
      <Each of={props.options}>
        {(option) => (
          <Toggle
            pressed={props.value === option().value}
            disabled={locked()}
            accessibilityLabel={option().label}
            accessibilityHint={option().hint}
            testID={
              props.testID != null
                ? `${props.testID}-${option().value}`
                : undefined
            }
            tooltip={
              option().hint != null && option().hint !== "" ? (
                <Tooltip
                  placement="bottom"
                  class="rounded-(--radius-sm) bg-popover px-2 py-1 border border-border shadow-sm"
                >
                  <Text class="text-[12px] text-popover-foreground">
                    {option().hint}
                  </Text>
                </Tooltip>
              ) : undefined
            }
            onChange={({ pressed }) => {
              if (pressed) {
                props.onChange(option().value);
              }
            }}
            class={[
              "group h-[22px] px-2.5 rounded-(--radius-sm)",
              "hover:bg-surface/60",
              "aria-pressed:bg-surface aria-pressed:shadow-sm",
              "aria-pressed:border aria-pressed:border-line-2",
              "disabled:opacity-50",
            ].join(" ")}
          >
            <View class="flex-row items-center gap-1">
              <If when={option().icon}>
                {(name) => (
                  <Icon
                    name={name()}
                    size={12}
                    color={
                      props.value === option().value
                        ? "foreground"
                        : "muted-foreground"
                    }
                    decorative
                  />
                )}
              </If>
              <Text
                class={[
                  "text-[12px] leading-[16px] text-muted-foreground",
                  "group-aria-pressed:text-foreground group-aria-pressed:font-medium",
                ].join(" ")}
              >
                {option().label}
              </Text>
              <If when={(option().badge ?? 0) > 0}>
                <View
                  testID={props.testID != null ? `${props.testID}-${option().value}-badge` : undefined}
                  class="min-w-[14px] h-[14px] px-1 rounded-full bg-primary items-center justify-center"
                >
                  <Text class="text-[10px] leading-[12px] font-semibold text-primary-foreground">
                    {String(option().badge)}
                  </Text>
                </View>
              </If>
            </View>
          </Toggle>
        )}
      </Each>
    </ToggleGroup>
  );
}
