import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { AgentCommandHint } from "./agent-waiting";

export type AgentCommandLineProps = {
  readonly hint: AgentCommandHint;
  readonly onPress?: () => void;
  readonly testID?: string;
  readonly class?: string;
};

/**
 * Secondary “waiting: / running:” line; mono argv, tap opens Commands.
 * Prefix + argv stay preferred; detail shrinks with an ellipsis.
 */
export function AgentCommandLine(props: AgentCommandLineProps) {
  const prefix = () => (props.hint.kind === "running" ? "running:" : "waiting:");
  const body = (
    <View class="flex-row items-center gap-1 min-w-0 flex-1 overflow-hidden">
      <Text class="text-[11px] leading-[14px] text-fg-3 flex-none shrink-0">
        {prefix()}
      </Text>
      <Text class="font-mono text-[11px] leading-[14px] text-foreground flex-none shrink-0">
        {props.hint.argvShort}
      </Text>
      <Text class="text-[11px] leading-[14px] text-fg-3 flex-none shrink-0">·</Text>
      <Text class="text-[11px] leading-[14px] text-muted-foreground tabular-nums min-w-0 flex-1 shrink truncate">
        {props.hint.detail}
      </Text>
    </View>
  );
  const rowClass = [
    "flex-row items-center min-w-0 overflow-hidden",
    props.class ?? "",
  ].join(" ");
  if (props.onPress == null) {
    return (
      <View
        testID={props.testID}
        accessibilityLabel={props.hint.text}
        class={rowClass}
      >
        {body}
      </View>
    );
  }
  return (
    <NshButton
      testID={props.testID}
      accessibilityLabel={props.hint.text}
      onPress={props.onPress}
      class={`${rowClass} rounded-(--radius) hover:bg-surface-2 active:bg-surface-3`}
    >
      {body}
    </NshButton>
  );
}
