import { Text, View, signal } from "nsh";
import type { Agent, TaskEdit } from "../../generated";
import { Button } from "../../ui";
import { formatDateTime, personName } from "./task-person";

export type TaskHistoryProps = {
  readonly edits: readonly TaskEdit[];
  readonly agents: readonly Agent[];
};

/** Changes of the task's text, newest first, each with the replaced text closed. */
export function TaskHistory(props: TaskHistoryProps) {
  return (
    <If when={props.edits.length > 0}>
      <View testID="task-history" class="gap-1.5">
        <Text class="text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
          History
        </Text>
        <Each of={[...props.edits].reverse()} key={(edit: TaskEdit) => `${edit.at}`}>
          {(edit, index) => <Entry edit={edit()} agents={props.agents} index={index()} />}
        </Each>
      </View>
    </If>
  );
}

function Entry(props: {
  readonly edit: TaskEdit;
  readonly agents: readonly Agent[];
  readonly index: number;
}) {
  const open = signal(false);
  return (
    <View class="gap-1">
      <View class="flex-row items-center gap-2">
        <Text class="text-[12px] text-foreground flex-1">
          {`${personName(props.edit.by, props.agents)} ${
            props.edit.removed_decision == null ? "changed the text" : "removed a decision"
          } · ${formatDateTime(props.edit.at)}`}
        </Text>
        <Button
          label={open() ? "Hide old text" : "Show old text"}
          variant="link"
          size="sm"
          testID={`task-history-toggle-${props.index}`}
          onPress={() => open.set(!open())}
        />
      </View>
      <If when={open()}>
        <View class="gap-1 pl-2 border-l border-border">
          <If when={props.edit.old_title != null}>
            <Text class="text-[12px] leading-[16px] text-muted-foreground">
              {`Title: ${props.edit.old_title ?? ""}`}
            </Text>
          </If>
          <If when={props.edit.removed_decision != null}>
            <Text class="text-[12px] leading-[16px] text-muted-foreground">
              {`Decision: ${props.edit.removed_decision ?? ""}`}
            </Text>
          </If>
          <If when={props.edit.old_description != null}>
            <Text class="text-[12px] leading-[16px] text-muted-foreground">
              {props.edit.old_description ?? ""}
            </Text>
          </If>
        </View>
      </If>
    </View>
  );
}
