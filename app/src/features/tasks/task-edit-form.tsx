import { Scroll, Text, View, signal, untracked } from "nsh";
import { editTask, errorMessage, type DaemonClient } from "../../api";
import type { Task } from "../../generated";
import { Button, TextInput } from "../../ui";

export type TaskEditFormProps = {
  readonly task: Task;
  readonly client: DaemonClient;
  /** Saved, or given up. */
  readonly onClose: () => void;
};

/**
 * Title and description of a task, editable. Only the changed fields are sent, compared with
 * what the form opened with, so an untouched field never undoes somebody else's change.
 */
export function TaskEditForm(props: TaskEditFormProps) {
  const opened = untracked(() => ({
    title: props.task.title,
    description: props.task.spec.description,
  }));
  const title = signal(opened.title);
  const description = signal(opened.description);
  const busy = signal(false);
  const error = signal<string | null>(null);

  async function save(): Promise<void> {
    if (busy()) {
      return;
    }
    const changed = {
      title: title() === opened.title ? undefined : title(),
      description: description() === opened.description ? undefined : description(),
    };
    if (changed.title === undefined && changed.description === undefined) {
      props.onClose();
      return;
    }
    busy.set(true);
    error.set(null);
    try {
      await editTask(props.client, props.task.id, changed);
      props.onClose();
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      busy.set(false);
    }
  }

  return (
    <Scroll testID="task-edit-form" class="flex-1 min-h-0" contentClass="gap-2">
      <Text class="text-[12px] font-medium text-foreground">Title</Text>
      <TextInput
        testID="task-edit-title"
        value={title()}
        onChange={(value) => title.set(value)}
        disabled={busy()}
        accessibilityLabel="Task title"
      />
      <Text class="text-[12px] font-medium text-foreground">Description</Text>
      <TextInput
        testID="task-edit-description"
        multiline
        value={description()}
        onChange={(value) => description.set(value)}
        disabled={busy()}
        accessibilityLabel="Task description"
        class="min-h-[160px]"
      />
      <If when={error() != null}>
        <Text testID="task-edit-error" class="text-[12px] leading-[16px] text-destructive">
          {error() ?? ""}
        </Text>
      </If>
      <View class="flex-row gap-2 justify-end">
        <Button label="Cancel" testID="task-edit-cancel" disabled={busy()} onPress={props.onClose} />
        <Button
          label="Save"
          variant="primary"
          testID="task-edit-save"
          busy={busy()}
          disabled={busy()}
          onPress={() => void save()}
        />
      </View>
    </Scroll>
  );
}
