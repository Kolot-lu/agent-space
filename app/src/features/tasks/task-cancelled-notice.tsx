import { Text, View, linkedSignal, signal, untracked, computed } from "nsh";
import { errorMessage, reopenTask, type DaemonClient } from "../../api";
import type { Agent, Task } from "../../generated";
import { Button } from "../../ui";
import { formatDateTime, personName } from "./task-person";

export type TaskCancelledNoticeProps = {
  readonly task: Task;
  readonly client: DaemonClient;
  readonly agents: readonly Agent[];
};

/** Who gave a task up, when and why, and the way back. */
export function TaskCancelledNotice(props: TaskCancelledNoticeProps) {
  const busy = signal(false);
  // An error belongs to the task it was said about.
  const taskId = computed(() => props.task.id);
  const error = linkedSignal<string | null>(() => {
    taskId();
    return untracked(() => null);
  });
  const who = (): string => {
    const cancellation = props.task.cancellation;
    return cancellation == null
      ? "Cancelled"
      : `Cancelled by ${personName(cancellation.by, props.agents)} · ${formatDateTime(cancellation.at)}`;
  };

  async function reopen(): Promise<void> {
    if (busy()) {
      return;
    }
    busy.set(true);
    error.set(null);
    try {
      await reopenTask(props.client, props.task.id);
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      busy.set(false);
    }
  }

  return (
    <View testID="task-cancelled" class="gap-1.5 rounded-(--radius) border border-border bg-surface-2 px-3 py-2.5">
      <Text testID="task-cancelled-by" class="text-[12px] font-medium text-foreground">
        {who()}
      </Text>
      <If when={props.task.cancellation?.reason != null}>
        <Text testID="task-cancelled-reason" class="text-[13px] leading-[18px] text-muted-foreground">
          {props.task.cancellation?.reason ?? ""}
        </Text>
      </If>
      <If when={error() != null}>
        <Text testID="task-reopen-error" class="text-[12px] leading-[16px] text-destructive">
          {error() ?? ""}
        </Text>
      </If>
      <Button
        label="Reopen"
        testID="task-reopen"
        size="sm"
        class="self-start"
        busy={busy()}
        disabled={busy()}
        onPress={() => void reopen()}
      />
    </View>
  );
}
