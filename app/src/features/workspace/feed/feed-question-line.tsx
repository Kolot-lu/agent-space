import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import { Icon, formatClockHm } from "../../../ui";

export type FeedQuestionLineProps = {
  readonly testID?: string;
  readonly at: number;
  readonly text: string;
  readonly onOpen?: () => void;
};

/**
 * Compact feed line for a question entry. Opens the escalated card when present.
 */
export function FeedQuestionLine(props: FeedQuestionLineProps) {
  return (
    <NshButton
      testID={props.testID}
      accessibilityLabel={props.text}
      onPress={() => props.onOpen?.()}
      class="w-full"
    >
      <View class="flex-row items-start gap-2.5 py-1 min-w-0">
        <Text class="w-10 flex-none font-mono text-[12px] leading-[16px] text-term-dim">
          {formatClockHm(props.at)}
        </Text>
        <Icon name="message" size={12} color="s-wait" decorative />
        <Text class="flex-1 min-w-0 text-[13px] leading-[18px] text-term-fg">
          {props.text}
        </Text>
      </View>
    </NshButton>
  );
}
