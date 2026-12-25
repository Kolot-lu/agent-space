import { Text, View } from "nsh";
import { Banner, Button } from "../../ui";
import type { RuleBatch } from "../../generated";
import { batchLine, type RulesBatch } from "./rules-batch";

export type RulesBatchRowProps = {
  readonly batch: RuleBatch | null;
  readonly state: RulesBatch;
  readonly nowMs: number;
};

/** One strip under the Rules header: the last coordinator batch with an Undo, or the undo result. */
export function RulesBatchRow(props: RulesBatchRowProps) {
  const state = props.state;
  const shown = () => props.batch != null || state.notice() != null || state.error() != null;
  return (
    <If when={shown()}>
    <View class="px-5 pb-2 gap-1.5">
      <If when={props.batch}>
        {(batch) => (
          <Banner
            tone="info"
            icon="message"
            testID="rules-batch"
            actions={
              <Button
                label="Undo"
                size="sm"
                testID="rules-batch-undo"
                busy={state.undoing()}
                disabled={state.undoing()}
                onPress={() => void state.undo()}
              />
            }
          >
            <Text class="text-[13px] text-foreground">{batchLine(batch(), props.nowMs)}</Text>
          </Banner>
        )}
      </If>
      <If when={state.notice()}>
        {(text) => (
          <Text testID="rules-batch-notice" class="text-[13px] text-muted-foreground">
            {text()}
          </Text>
        )}
      </If>
      <If when={state.error()}>
        {(text) => (
          <Text testID="rules-batch-error" class="text-[13px] text-destructive">
            {text()}
          </Text>
        )}
      </If>
    </View>
    </If>
  );
}
