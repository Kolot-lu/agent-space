import { Text, View, signal } from "nsh";
import { cancelTask, errorMessage, type DaemonClient } from "../../api";
import type { Task } from "../../generated";
import { AlertDialog, Button, TextInput } from "../../ui";

/** Characters a cancellation reason may have. */
export const CANCEL_REASON_MAX = 500;

export type TaskCancelDialogProps = {
  readonly task: Task;
  readonly client: DaemonClient;
  /** Cancelled, or kept. */
  readonly onClose: () => void;
};

/** Asks before a task is given up, with an optional reason. */
export function TaskCancelDialog(props: TaskCancelDialogProps) {
  const reason = signal("");
  const busy = signal(false);
  const error = signal<string | null>(null);
  // Counted as the daemon counts: characters after trimming, not UTF-16 units.
  const length = () => [...reason().trim()].length;
  const tooLong = () => length() > CANCEL_REASON_MAX;

  async function cancel(): Promise<void> {
    if (busy() || tooLong()) {
      return;
    }
    busy.set(true);
    error.set(null);
    try {
      const text = reason().trim();
      await cancelTask(props.client, props.task.id, text === "" ? undefined : text);
      props.onClose();
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      busy.set(false);
    }
  }

  return (
    <AlertDialog
      open
      busy={busy()}
      testID="task-cancel"
      title={`Cancel "${props.task.title}"?`}
      description="Nothing of it will be merged. The agent is told to stop."
      onDismiss={props.onClose}
      actions={
        <>
          <Button label="Keep task" testID="task-cancel-keep" disabled={busy()} onPress={props.onClose} />
          <Button
            label="Cancel task"
            variant="danger"
            testID="task-cancel-confirm"
            busy={busy()}
            disabled={busy() || tooLong()}
            onPress={() => void cancel()}
          />
        </>
      }
    >
      <View class="gap-1">
        <TextInput
          testID="task-cancel-reason"
          multiline
          value={reason()}
          onChange={(value) => reason.set(value)}
          disabled={busy()}
          placeholder="Why? (optional)"
          accessibilityLabel="Reason for cancelling"
          class="min-h-[64px]"
        />
        <Text
          testID="task-cancel-count"
          class={[
            "text-[11px] tabular-nums self-end",
            tooLong() ? "text-destructive" : "text-fg-3",
          ].join(" ")}
        >
          {`${length()} / ${CANCEL_REASON_MAX}`}
        </Text>
      </View>
      <If when={error() != null}>
        <Text testID="task-cancel-error" class="text-[12px] leading-[16px] text-destructive">
          {error() ?? ""}
        </Text>
      </If>
    </AlertDialog>
  );
}
