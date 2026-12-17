import { Text, View } from "nsh";
import type { CommandProgress } from "../../generated";
import { formatProgress } from "./format";

export type ProgressSummaryProps = {
  readonly progress: CommandProgress | undefined;
  readonly testID?: string;
};

/**
 * Progress line with neutral counts, green ✓, and red ✗ only when failed > 0.
 */
export function ProgressSummary(props: ProgressSummaryProps) {
  const progress = props.progress;
  if (progress == null) {
    return null;
  }
  if (progress.type === "build") {
    return (
      <Text
        testID={props.testID}
        class="text-[12px] tabular-nums text-muted-foreground"
      >
        {formatProgress(progress) ?? ""}
      </Text>
    );
  }
  const done = progress.passed + progress.failed + progress.skipped;
  const total = progress.total != null ? String(progress.total) : "?";
  const failClass =
    progress.failed > 0 ? "text-s-fail" : "text-muted-foreground";
  return (
    <View
      testID={props.testID}
      class="flex-row flex-wrap items-center gap-1"
    >
      <Text class="text-[12px] tabular-nums text-muted-foreground">
        {`${done}/${total}`}
      </Text>
      <Text class="text-[12px] tabular-nums text-s-done">
        {`✓ ${progress.passed}`}
      </Text>
      <Text class={`text-[12px] tabular-nums ${failClass}`}>
        {`✗ ${progress.failed}`}
      </Text>
    </View>
  );
}
