import type { JSX } from "nsh";
import { Text, View } from "nsh";

export type EmptyStateProps = {
  readonly title: string;
  readonly description?: string;
  readonly testID?: string;
  readonly class?: string;
  readonly action?: JSX.Element;
};

/**
 * Centered empty placeholder for lists and panels.
 */
export function EmptyState(props: EmptyStateProps) {
  return (
    <View
      testID={props.testID}
      class={[
        "flex-1 items-center justify-center gap-2 px-6 py-8",
        props.class ?? "",
      ].join(" ")}
    >
      <Text class="text-[15px] leading-[20px] font-semibold text-foreground text-center">
        {props.title}
      </Text>
      <If when={props.description != null && props.description !== ""}>
        <Text class="text-[13px] leading-[18px] text-muted-foreground text-center max-w-[360px]">
          {props.description}
        </Text>
      </If>
      <If when={props.action != null}>
        <View class="mt-2">{props.action}</View>
      </If>
    </View>
  );
}
