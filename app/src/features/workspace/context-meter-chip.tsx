import { Text, View } from "nsh";
import { ProgressBar, textTooltip } from "../../ui";
import type { ContextMeter } from "./context-meter";

const TEXT_TONE = { default: "text-fg-2", warn: "text-s-wait", fail: "text-s-fail" } as const;

/**
 * How full the agent's context window is: a thin bar and `144K / 400K`, warning from 80 %,
 * danger from 95 %.
 */
export function ContextMeterChip(props: { readonly meter: ContextMeter; readonly testID: string }) {
  return (
    <View
      testID={props.testID}
      accessible
      accessibilityLabel={`Context used: ${props.meter.label} tokens`}
      tooltip={textTooltip(props.meter.tooltip)}
      class="h-(--control-h-sm) flex-none flex-row items-center gap-1.5 px-2"
    >
      <ProgressBar
        value={props.meter.percent}
        tone={props.meter.tone === "default" ? "default" : props.meter.tone === "warn" ? "warn" : "fail"}
        class="w-10"
        testID={`${props.testID}-bar`}
      />
      <Text
        testID={`${props.testID}-label`}
        class={`text-[12px] leading-[16px] tabular-nums ${TEXT_TONE[props.meter.tone]}`}
      >
        {props.meter.label}
      </Text>
    </View>
  );
}
