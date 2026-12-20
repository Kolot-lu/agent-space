import { View } from "nsh";
import { Button } from "../../../ui";

export type FeedHarnessToolsProps = {
  readonly onAllow: () => void;
  readonly onReloadFail: () => void;
  readonly onOlder: () => void;
  readonly onStop: () => void;
  readonly onLive: () => void;
  readonly onOther: () => void;
  readonly onResolveQuestion: () => void;
};

/**
 * Buttons that drive the Feed fake daemon in tests.
 */
export function FeedHarnessTools(props: FeedHarnessToolsProps) {
  return (
    <View class="flex-row flex-wrap items-center gap-2 px-2 py-1 border-b border-border flex-none">
      <Button label="Allow loads" size="sm" testID="feed-harness-fail" onPress={props.onAllow} />
      <Button label="Reload fail" size="sm" testID="feed-harness-reload-fail" onPress={props.onReloadFail} />
      <Button label="Older pages" size="sm" testID="feed-harness-older" onPress={props.onOlder} />
      <Button label="Stop now" size="sm" testID="feed-harness-stop" onPress={props.onStop} />
      <Button label="Push live" size="sm" testID="feed-harness-live" onPress={props.onLive} />
      <Button label="Other project" size="sm" testID="feed-harness-other" onPress={props.onOther} />
      <Button
        label="Resolve question"
        size="sm"
        testID="feed-harness-resolve-question"
        onPress={props.onResolveQuestion}
      />
    </View>
  );
}
