import { Text, View, cleanup } from "nsh";
import type { DaemonClient } from "../../api";
import type { MessageTargetDto, ProjectId } from "../../generated";
import { Button } from "../../ui";
import {
  createMessageTarget,
  openTarget,
  type MessageActionState,
  type MessageNav,
} from "./message-target";

export type MessageActionsProps = {
  readonly client: DaemonClient;
  readonly project: ProjectId;
  readonly target: MessageTargetDto;
  readonly nav: MessageNav;
  readonly testID: string;
};

/**
 * Approve / Reject when the message points at one pending item, otherwise Open.
 * Follows `changeset_changed` / `rules_changed` so a decision made elsewhere shows here too.
 */
export function MessageActions(props: MessageActionsProps) {
  const target = createMessageTarget({
    client: props.client,
    project: props.project,
    target: props.target,
  });
  void target.load();
  const stop = props.client.subscribe?.((event) => {
    if (event.type === "changeset_changed" || event.type === "rules_changed") {
      void target.load();
    }
  });
  cleanup(() => stop?.());

  const note = () => {
    const state = target.state();
    if (state.kind === "error") {
      return state.text;
    }
    return state.kind === "loading" ? "" : state.note;
  };

  return (
    <View testID={props.testID} class="flex-row flex-wrap items-center gap-2 pt-0.5">
      <If when={target.state().kind === "decide"}>
        <View class="flex-row items-center gap-2">
          <Button
            label="Approve"
            size="sm"
            variant="primary"
            testID={`${props.testID}-approve`}
            busy={target.acting()}
            disabled={target.acting()}
            onPress={() => void target.decide(true)}
          />
          <Button
            label="Reject"
            size="sm"
            variant="dangerOutline"
            testID={`${props.testID}-reject`}
            disabled={target.acting()}
            onPress={() => void target.decide(false)}
          />
        </View>
      </If>
      <If when={openLabel(target.state())}>
        {(label) => (
          <Button
            label={label()}
            size="sm"
            icon="arrow-right"
            testID={`${props.testID}-open`}
            onPress={() => openTarget(props.target, props.nav)}
          />
        )}
      </If>
      <If when={note() !== ""}>
        <Text
          testID={`${props.testID}-note`}
          class={[
            "text-[12px] leading-[16px]",
            target.state().kind === "error" ? "text-destructive" : "text-muted-foreground",
          ].join(" ")}
        >
          {note()}
        </Text>
      </If>
    </View>
  );
}

function openLabel(state: MessageActionState): string | null {
  return state.kind === "open" ? state.label : null;
}
