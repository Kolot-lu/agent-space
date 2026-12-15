import { Text, View } from "nsh";
import { Progress } from "nsh/base";

export type LoadingIndicatorVariant = "spinner" | "skeleton";

export type LoadingIndicatorProps = {
  readonly label?: string;
  readonly testID?: string;
  readonly variant?: LoadingIndicatorVariant;
  readonly class?: string;
};

/**
 * Reusable loading state: indeterminate spinner (+ optional label) or skeleton rows.
 */
export function LoadingIndicator(props: LoadingIndicatorProps) {
  const variant = props.variant ?? "spinner";
  return (
    <View
      testID={props.testID}
      class={["gap-2", props.class ?? ""].join(" ")}
      accessibilityLabel={props.label ?? "Loading"}
    >
      <If when={variant === "spinner"}>
        <View class="flex-row items-center gap-2">
          <Progress
            value={0}
            indeterminate
            accessibilityLabel={props.label ?? "Loading"}
            class="w-8 flex-none"
            trackClass="h-1.5 w-8 overflow-hidden rounded-full bg-muted"
            indicatorClass="h-full w-1/2 rounded-full bg-primary animate-pulse motion-reduce:animate-none"
          />
          <If when={props.label != null && props.label !== ""}>
            <Text class="text-[13px] leading-[18px] text-muted-foreground">{props.label}</Text>
          </If>
        </View>
      </If>
      <If when={variant === "skeleton"}>
        <View class="gap-2" accessibilityElementsHidden importantForAccessibility="no">
          <View class="h-3 w-[55%] rounded-(--radius-sm) bg-muted animate-pulse motion-reduce:animate-none" />
          <View class="h-3 w-[40%] rounded-(--radius-sm) bg-muted animate-pulse motion-reduce:animate-none" />
          <View class="h-3 w-[70%] rounded-(--radius-sm) bg-muted animate-pulse motion-reduce:animate-none" />
        </View>
        <If when={props.label != null && props.label !== ""}>
          <Text class="text-[13px] leading-[18px] text-muted-foreground">{props.label}</Text>
        </If>
      </If>
    </View>
  );
}
