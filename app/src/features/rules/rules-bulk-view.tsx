import { Text, View } from "nsh";
import { AlertDialog, Banner, Button, ProgressBar } from "../../ui";
import type { RulesBulk } from "./rules-bulk";

export type RulesBulkBarProps = {
  readonly bulk: RulesBulk;
  readonly count: number;
  /** Opens the Feed, where the coordinator answers. */
  readonly onOpenFeed?: () => void;
};

/**
 * Proposed tab toolbar: Approve all (with a count confirm and progress) and coordinator triage.
 */
export function RulesBulkBar(props: RulesBulkBarProps) {
  const bulk = props.bulk;
  const percent = () =>
    bulk.bulkTotal() === 0 ? 0 : Math.round((bulk.bulkDone() / bulk.bulkTotal()) * 100);
  return (
    <View testID="rules-bulk" class="gap-2 pb-3">
      <View class="flex-row flex-wrap items-center gap-2">
        <Text class="flex-1 min-w-[160px] text-[13px] text-muted-foreground">
          {props.count === 1 ? "1 proposal waits for you" : `${props.count} proposals wait for you`}
        </Text>
        <Button
          label="Ask the coordinator to triage"
          icon="message"
          size="sm"
          testID="rules-triage-open"
          disabled={bulk.bulkRunning()}
          onPress={bulk.openTriage}
        />
        <Button
          label={`Approve all (${props.count})`}
          icon="check"
          size="sm"
          variant="primary"
          testID="rules-approve-all"
          disabled={bulk.bulkRunning() || props.count === 0}
          busy={bulk.bulkRunning()}
          onPress={bulk.openApproveAll}
        />
      </View>
      <If when={bulk.bulkRunning()}>
        <View testID="rules-approve-all-progress" class="gap-1">
          <Text class="text-[12px] text-muted-foreground">
            {`Approving ${bulk.bulkDone()} of ${bulk.bulkTotal()}…`}
          </Text>
          <ProgressBar value={percent()} accessibilityLabel="Approving proposals" />
        </View>
      </If>
      <If when={bulk.bulkError()}>
        {(text) => (
          <Text testID="rules-approve-all-error" class="text-[13px] text-destructive">
            {text()}
          </Text>
        )}
      </If>
      <TriagePanel bulk={bulk} count={props.count} onOpenFeed={props.onOpenFeed} />
      <AlertDialog
        open={bulk.approveAllOpen()}
        title={`Approve all ${props.count} proposed rules?`}
        description="Every proposal becomes an active rule that agents follow. You can retire rules later one by one."
        onDismiss={bulk.closeApproveAll}
        testID="rules-approve-all-confirm"
        actions={
          <>
            <Button label="Cancel" testID="rules-approve-all-cancel" onPress={bulk.closeApproveAll} />
            <Button
              label={`Approve ${props.count}`}
              variant="primary"
              testID="rules-approve-all-confirm-yes"
              onPress={() => void bulk.approveAll()}
            />
          </>
        }
      />
    </View>
  );
}

function TriagePanel(props: RulesBulkBarProps) {
  const bulk = props.bulk;
  return (
    <If when={bulk.triageOpen()}>
      <Banner
        tone={bulk.triageSent() ? "success" : "info"}
        icon="message"
        testID="rules-triage"
        actions={
          bulk.triageSent() ? (
            <>
              <If when={props.onOpenFeed != null}>
                <Button label="Open Feed" size="sm" testID="rules-triage-feed" onPress={() => props.onOpenFeed?.()} />
              </If>
              <Button label="Close" size="sm" variant="ghost" testID="rules-triage-close" onPress={bulk.closeTriage} />
            </>
          ) : (
            <>
              <Button label="Cancel" size="sm" variant="ghost" testID="rules-triage-cancel" onPress={bulk.closeTriage} />
              <Button
                label={bulk.coordinatorRunning() ? "Send" : "Start coordinator and send"}
                size="sm"
                variant="primary"
                testID="rules-triage-send"
                busy={bulk.triageSending()}
                disabled={bulk.triageSending()}
                onPress={() => void bulk.sendTriage()}
              />
            </>
          )
        }
      >
        <View class="gap-1">
          <Text testID="rules-triage-text" class="text-[13px] leading-[18px] text-foreground">
            {triageText(bulk, props.count)}
          </Text>
          <If when={bulk.triageError()}>
            {(text) => (
              <Text testID="rules-triage-error" class="text-[12px] text-destructive">
                {text()}
              </Text>
            )}
          </If>
        </View>
      </Banner>
    </If>
  );
}

function triageText(bulk: RulesBulk, count: number): string {
  if (bulk.triageSent()) {
    return "Sent. The coordinator answers in the Feed with the rules it would reject; approve the rest here.";
  }
  const ask = `The coordinator reviews the ${count} proposals and tells you which to reject. It cannot approve or reject them itself.`;
  return bulk.coordinatorRunning()
    ? ask
    : `No coordinator is running; sending will start one. ${ask}`;
}
