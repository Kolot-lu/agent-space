import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";

export type StepperProps = {
  readonly value: number;
  readonly onChange: (value: number) => void;
  readonly min?: number;
  readonly max?: number;
  readonly step?: number;
  readonly disabled?: boolean;
  readonly accessibilityLabel?: string;
  readonly testID?: string;
  readonly class?: string;
};

/**
 * Compact ± stepper (design `.stepper`): fixed ~88 px wide, value ~36 px.
 */
export function Stepper(props: StepperProps) {
  const min = props.min ?? 1;
  const max = props.max ?? 8;
  const step = props.step ?? 1;
  const locked = () => props.disabled === true;
  const atMin = () => props.value <= min;
  const atMax = () => props.value >= max;

  function bump(delta: number): void {
    if (locked()) {
      return;
    }
    const next = Math.min(max, Math.max(min, props.value + delta * step));
    if (next !== props.value) {
      props.onChange(next);
    }
  }

  return (
    <View
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel}
      role="group"
      class={[
        "h-[26px] w-[88px] flex-none flex-row overflow-hidden rounded-[6px] border border-border bg-card",
        props.class ?? "",
      ].join(" ")}
    >
      <NshButton
        testID={props.testID != null ? `${props.testID}-dec` : undefined}
        accessibilityLabel="Fewer"
        disabled={locked() || atMin()}
        onPress={() => bump(-1)}
        class="w-[26px] h-[26px] flex-none items-center justify-center enabled:hover:bg-surface-2 active:bg-surface-3 disabled:opacity-40"
      >
        <Text class="text-[13px] text-foreground" accessibilityElementsHidden>
          −
        </Text>
      </NshButton>
      <View class="w-[36px] h-[26px] flex-none items-center justify-center border-x border-border">
        <Text
          testID={props.testID != null ? `${props.testID}-value` : undefined}
          accessibilityLiveRegion="polite"
          class="text-[13px] font-semibold tabular-nums text-foreground"
        >
          {() => String(props.value)}
        </Text>
      </View>
      <NshButton
        testID={props.testID != null ? `${props.testID}-inc` : undefined}
        accessibilityLabel="More"
        disabled={locked() || atMax()}
        onPress={() => bump(1)}
        class="w-[26px] h-[26px] flex-none items-center justify-center enabled:hover:bg-surface-2 active:bg-surface-3 disabled:opacity-40"
      >
        <Text class="text-[13px] text-foreground" accessibilityElementsHidden>
          +
        </Text>
      </NshButton>
    </View>
  );
}
