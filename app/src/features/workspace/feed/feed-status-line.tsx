import { Text, View } from "nsh";
import { formatClockHm, Icon } from "../../../ui";

export type FeedStatusLineProps = {
  readonly testID?: string;
  readonly at: number;
  readonly author?: string;
  readonly text: string;
  readonly system?: boolean;
};

/**
 * Compact feed line: time, optional author, body. System lines are muted.
 */
export function FeedStatusLine(props: FeedStatusLineProps) {
  return (
    <View
      testID={props.testID}
      class="flex-row items-start gap-2.5 py-1 min-w-0"
    >
      <Text class="w-10 flex-none font-mono text-[12px] leading-[16px] text-term-dim">
        {formatClockHm(props.at)}
      </Text>
      <Icon
        name={props.system === true ? "pause" : "spark"}
        size={12}
        color={props.system === true ? "s-pause" : "accent"}
        decorative
      />
      <View class="flex-1 min-w-0 gap-0.5">
        <If when={props.author != null && props.author !== ""}>
          <Text class="text-[12px] leading-[16px] font-semibold text-term-fg">
            {props.author}
          </Text>
        </If>
        <Text
          class={
            props.system === true
              ? "text-[13px] leading-[18px] text-term-dim"
              : "text-[13px] leading-[18px] text-term-fg"
          }
        >
          {props.text}
        </Text>
      </View>
    </View>
  );
}
