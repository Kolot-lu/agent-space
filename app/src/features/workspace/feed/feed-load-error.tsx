import { Text, View } from "nsh";
import { Button } from "../../../ui";

export type FeedLoadErrorProps = {
  readonly message: string | null;
  readonly onRetry: () => void;
};

/**
 * Inline load error with Retry.
 */
export function FeedLoadError(props: FeedLoadErrorProps) {
  return (
    <If when={props.message != null && props.message !== ""}>
      <View
        testID="feed-load-error"
        class="px-5 py-2 flex-row items-center gap-2 flex-none"
      >
        <Text class="flex-1 text-[13px] leading-[18px] text-destructive">
          {props.message}
        </Text>
        <Button
          label="Retry"
          size="sm"
          testID="feed-load-retry"
          onPress={() => props.onRetry()}
        />
      </View>
    </If>
  );
}
