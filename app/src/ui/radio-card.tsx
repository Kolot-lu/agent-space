import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { Radio, RadioGroup } from "nsh/base";

export type RadioCardGroupProps = {
  readonly accessibilityLabel: string;
  readonly children?: JSX.Element;
  readonly testID?: string;
};

/**
 * Horizontal set of radio cards (design device profile).
 */
export function RadioCardGroup(props: RadioCardGroupProps) {
  return (
    <RadioGroup
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel}
      axis="horizontal"
      class="flex-row gap-2"
    >
      {props.children}
    </RadioGroup>
  );
}

export type RadioCardProps = {
  readonly label: string;
  readonly description: string;
  readonly checked: boolean;
  readonly disabled?: boolean;
  readonly testID?: string;
  readonly onSelect: () => void;
};

function cardClass(checked: boolean): string {
  return [
    "group flex-1 flex-row items-start gap-2.5 rounded-(--radius-panel) border px-3 py-2.5",
    "focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring",
    "disabled:opacity-50",
    checked
      ? "border-accent bg-accent-soft hover:bg-accent-soft active:bg-accent-soft"
      : "border-border bg-card hover:bg-surface-2 active:bg-surface-3",
  ].join(" ");
}

/**
 * One radio option drawn as a bordered card with a title and one-line help.
 */
export function RadioCard(props: RadioCardProps) {
  return (
    <Radio
      testID={props.testID}
      checked={props.checked}
      disabled={props.disabled}
      accessibilityLabel={props.label}
      onChange={() => props.onSelect()}
      class={cardClass(props.checked)}
    >
      <View
        class={
          props.checked
            ? "mt-0.5 size-3.5 items-center justify-center rounded-full border-[1.5px] border-accent"
            : "mt-0.5 size-3.5 items-center justify-center rounded-full border-[1.5px] border-border"
        }
      >
        <View
          class={
            props.checked
              ? "size-1.5 rounded-full bg-accent"
              : "size-1.5 rounded-full bg-transparent"
          }
        />
      </View>
      <View class="flex-1 min-w-0 gap-0.5">
        <Text class="text-[13px] font-semibold text-foreground">{props.label}</Text>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">
          {props.description}
        </Text>
      </View>
    </Radio>
  );
}
