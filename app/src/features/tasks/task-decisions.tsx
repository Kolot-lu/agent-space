import { Text, View, signal } from "nsh";
import { addTaskDecision, errorMessage, removeTaskDecision, type DaemonClient } from "../../api";
import type { Agent, Task, TaskDecision } from "../../generated";
import { Button, IconButton, TextInput, textTooltip } from "../../ui";
import { formatDateTime, personName } from "./task-person";

/** Characters a decision may have. */
export const DECISION_MAX = 1000;

export type TaskDecisionsProps = {
  readonly task: Task;
  readonly client: DaemonClient;
  readonly agents: readonly Agent[];
};

/** What was decided about a task, numbered; closed for a done or cancelled one. */
export function TaskDecisions(props: TaskDecisionsProps) {
  const text = signal("");
  const busy = signal(false);
  const error = signal<string | null>(null);
  const open = () => props.task.status.type !== "done" && props.task.status.type !== "cancelled";
  const decisions = () => props.task.decisions ?? [];
  const length = () => [...text().trim()].length;
  const ready = () => length() > 0 && length() <= DECISION_MAX && !busy();

  async function change(work: () => Promise<unknown>): Promise<boolean> {
    if (busy()) {
      return false;
    }
    busy.set(true);
    error.set(null);
    try {
      await work();
      return true;
    } catch (err) {
      error.set(errorMessage(err));
      return false;
    } finally {
      busy.set(false);
    }
  }

  async function add(): Promise<void> {
    if (!ready()) {
      return;
    }
    const added = await change(() => addTaskDecision(props.client, props.task.id, text().trim()));
    if (added) {
      text.set("");
    }
  }

  return (
    <If when={open() || decisions().length > 0}>
      <View testID="task-decisions" class="gap-1.5">
        <Text class="text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
          Decisions
        </Text>
        <Each of={decisions()} key={(decision: TaskDecision) => `${decision.at}:${decision.text}`}>
          {(decision, index) => (
            <View
              testID={`task-decision-${index() + 1}`}
              tooltip={textTooltip(
                `${personName(decision().by, props.agents)} · ${formatDateTime(decision().at)}`,
              )}
              class="flex-row items-start gap-2"
            >
              <Text class="text-[13px] leading-[18px] text-fg-3 tabular-nums">{`${index() + 1}.`}</Text>
              <Text class="flex-1 min-w-0 text-[13px] leading-[18px] text-foreground">
                {decision().text}
              </Text>
              <If when={open()}>
                <IconButton
                  icon="x"
                  size="sm"
                  variant="ghost"
                  disabled={busy()}
                  accessibilityLabel={`Remove decision ${index() + 1}`}
                  testID={`task-decision-remove-${index() + 1}`}
                  onPress={() =>
                    void change(() => removeTaskDecision(props.client, props.task.id, index() + 1))
                  }
                />
              </If>
            </View>
          )}
        </Each>
        <If when={open()}>
          <View class="flex-row items-center gap-2">
            <TextInput
              testID="task-decision-input"
              value={text()}
              onChange={(value) => text.set(value)}
              onSubmit={() => void add()}
              disabled={busy()}
              placeholder="Add a decision"
              accessibilityLabel="New decision"
              class="flex-1 min-w-0"
            />
            <Button label="Add" size="sm" testID="task-decision-add" disabled={!ready()} onPress={() => void add()} />
          </View>
          <If when={length() > 0}>
            <Text
              testID="task-decision-count"
              class={[
                "text-[11px] tabular-nums self-end",
                length() > DECISION_MAX ? "text-destructive" : "text-fg-3",
              ].join(" ")}
            >
              {`${length()} / ${DECISION_MAX}`}
            </Text>
          </If>
        </If>
        <If when={error() != null}>
          <Text testID="task-decision-error" class="text-[12px] leading-[16px] text-destructive">
            {error() ?? ""}
          </Text>
        </If>
      </View>
    </If>
  );
}
