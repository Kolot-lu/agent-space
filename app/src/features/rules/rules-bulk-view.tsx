import { Text, View } from "nsh";
import { AlertDialog, Banner, Button, ProgressBar } from "../../ui";
import { bulkCopy, type BulkKind, type RulesBulk } from "./rules-bulk";

export type RulesBulkBarProps = {
  readonly bulk: RulesBulk;
  readonly count: number;
  /** Opens the Feed, where the coordinator answers. */
  readonly onOpenFeed?: () => void;
};

/**
 * Proposed tab toolbar: Approve all / Reject all (count confirm, progress) and coordinator triage.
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
          label="Ask the coordinator to decide"
          icon="message"
          size="sm"
          testID="rules-triage-open"
          disabled={bulk.bulkRunning()}
          onPress={bulk.openTriage}
        />
        <Button
          label={`Reject all (${props.count})`}
          icon="x"
          size="sm"
          variant="dangerOutline"
          testID="rules-reject-all"
          disabled={bulk.bulkRunning() || props.count === 0}
          busy={bulk.bulkRunning() && bulk.bulkKind() === "reject"}
          onPress={() => bulk.openConfirm("reject")}
        />
        <Button
          label={`Approve all (${props.count})`}
          icon="check"
          size="sm"
          variant="primary"
          testID="rules-approve-all"
          disabled={bulk.bulkRunning() || props.count === 0}
          busy={bulk.bulkRunning() && bulk.bulkKind() === "approve"}
          onPress={() => bulk.openConfirm("approve")}
        />
      </View>
      <If when={bulk.bulkRunning()}>
        <View testID={`rules-${bulk.bulkKind()}-all-progress`} class="gap-1">
          <Text class="text-[12px] text-muted-foreground">
            {`${bulkCopy(bulk.bulkKind()).running} ${bulk.bulkDone()} of ${bulk.bulkTotal()}…`}
          </Text>
          <ProgressBar value={percent()} accessibilityLabel={`${bulkCopy(bulk.bulkKind()).running} proposals`} />
        </View>
      </If>
      <If when={bulk.bulkError()}>
        {(text) => (
          <Text testID={`rules-${bulk.bulkKind()}-all-error`} class="text-[13px] text-destructive">
            {text()}
          </Text>
        )}
      </If>
      <TriagePanel bulk={bulk} count={props.count} onOpenFeed={props.onOpenFeed} />
      <BulkConfirm bulk={bulk} count={props.count} />
    </View>
  );
}

const CONFIRM: Record<BulkKind, { readonly title: string; readonly description: string; readonly verb: string }> = {
  approve: {
    title: "Approve all",
    description: "Every proposal becomes an active rule that agents follow. You can retire rules later one by one.",
    verb: "Approve",
  },
  reject: {
    title: "Reject all",
    description: "Every proposal is rejected. Rejected rules stay listed below and can be restored one by one.",
    verb: "Reject",
  },
};

function BulkConfirm(props: { readonly bulk: RulesBulk; readonly count: number }) {
  const bulk = props.bulk;
  const copy = () => CONFIRM[bulk.confirmKind() ?? "approve"];
  const id = () => `rules-${bulk.confirmKind() ?? "approve"}-all`;
  return (
    <AlertDialog
      open={bulk.confirmKind() != null}
      title={`${copy().title} ${props.count} proposed rules?`}
      description={copy().description}
      onDismiss={bulk.closeConfirm}
      testID={`${id()}-confirm`}
      actions={
        <>
          <Button label="Cancel" testID={`${id()}-cancel`} onPress={bulk.closeConfirm} />
          <Button
            label={`${copy().verb} ${props.count}`}
            variant={bulk.confirmKind() === "reject" ? "danger" : "primary"}
            testID={`${id()}-confirm-yes`}
            onPress={() => void bulk.runConfirmed()}
          />
        </>
      }
    />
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
    return "Sent. The coordinator approves or rejects each proposal and posts its reasons in the Feed. You can undo any decision here.";
  }
  const ask = `The coordinator decides the ${count} proposals itself: it approves or rejects each one with a reason in the Feed. You can undo any decision here.`;
  return bulk.coordinatorRunning()
    ? ask
    : `No coordinator is running; sending will start one. ${ask}`;
}
