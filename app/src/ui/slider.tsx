import { View } from "nsh";
import { Slider as NshSlider } from "nsh/base";

export type SliderProps = {
  readonly value: number;
  readonly min?: number;
  readonly max?: number;
  readonly step?: number;
  readonly disabled?: boolean;
  readonly accessibilityLabel: string;
  readonly testID?: string;
  readonly class?: string;
  readonly onChange: (value: number) => void;
  readonly onFocusIn?: () => void;
  readonly onFocusOut?: () => void;
};

/**
 * Single-value slider: token track, accent range, visible thumb and focus ring.
 */
export function Slider(props: SliderProps) {
  return (
    <View
      class={["flex-1 min-w-0", props.class ?? ""].join(" ")}
      onFocusIn={props.onFocusIn}
      onFocusOut={props.onFocusOut}
    >
      <NshSlider
        value={props.value}
        min={props.min ?? 0}
        max={props.max ?? 100}
        step={props.step ?? 1}
        disabled={props.disabled}
        accessibilityLabel={props.accessibilityLabel}
        testID={props.testID}
        class="w-full"
        trackClass="h-6 justify-center"
        indicatorClass="h-1.5 rounded-full bg-muted"
        rangeClass="h-full rounded-full bg-accent"
        thumbClass="size-4 rounded-full bg-card border-2 border-foreground hover:border-accent active:border-accent focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring disabled:opacity-50"
        onChange={({ value }) => {
          if (typeof value === "number") {
            props.onChange(value);
          }
        }}
      />
    </View>
  );
}
