import { Text, View } from "nsh";
import { Button } from "../../ui";
import { formatPanicResultLine, type PanicResultView } from "./preview";

export type PanicResultBannerProps = {
  readonly result: PanicResultView;
  readonly onDismiss?: () => void;
};

/**
 * Short result banner after Panic (contract: "Stopped: N commands, M agents paused").
 */
export function PanicResultBanner(props: PanicResultBannerProps) {
  const failures = () => props.result.failures;
  return (
    <View
      testID="panic-result"
      accessibilityLabel="Panic result"
      class="flex-row items-start gap-3 border-b border-border bg-surface-2 px-4 py-2"
    >
      <View class="flex-1 min-w-0 gap-0.5">
        <Text
          testID="panic-result-line"
          class="text-[13px] leading-[18px] font-medium text-foreground"
        >
          {formatPanicResultLine(props.result)}
        </Text>
        <If when={failures().length > 0}>
          <Text
            testID="panic-result-failures"
            class="text-[12px] leading-[16px] text-destructive"
          >
            {failures().join(" · ")}
          </Text>
        </If>
      </View>
      <If when={props.onDismiss != null}>
        <Button
          label="Dismiss"
          size="sm"
          variant="ghost"
          testID="panic-result-dismiss"
          onPress={props.onDismiss}
        />
      </If>
    </View>
  );
}
