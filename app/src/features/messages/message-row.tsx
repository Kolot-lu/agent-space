import { Text, View, signal } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { DaemonClient } from "../../api";
import type { Agent, Message, ProjectId } from "../../generated";
import { Badge } from "../../ui";
import { MessageActions } from "./message-actions";
import type { MessageNav } from "./message-target";
import { messageKindLabel } from "./message-kind";
import { recipientLabel, senderLabel } from "./upsert-message";

export type MessageRowProps = {
  readonly message: Message;
  readonly agents: readonly Agent[];
  readonly testID?: string;
  /** With all three, a message with a target gets Approve/Reject or Open. */
  readonly actions?: MessageRowActions;
};

/** Daemon access and navigation for message actions. */
export type MessageRowActions = {
  readonly client: DaemonClient;
  readonly project: ProjectId;
  readonly nav: MessageNav;
};

/**
 * Timeline row: from → to, kind badge, subject, body with show more.
 */
export function MessageRow(props: MessageRowProps) {
  const expanded = signal(false);
  const from = () => senderLabel(props.message.from, props.agents);
  const to = () => recipientLabel(props.message.to, props.agents);
  const body = () => props.message.body;
  const long = () => body().split("\n").length > 3 || body().length > 180;

  return (
    <View
      testID={props.testID}
      class="w-full border-b border-border px-3 py-2.5 gap-1.5"
    >
      <View class="flex-row items-center gap-2 flex-wrap">
        <Text class="text-[12px] leading-[16px] font-semibold text-foreground">
          {from()}
          <Text class="font-normal text-muted-foreground">{" → "}</Text>
          {to()}
        </Text>
        <Badge
          status={kindStatus(props.message.kind)}
          label={messageKindLabel(props.message.kind)}
          testID={
            props.testID != null ? `${props.testID}-kind` : undefined
          }
        />
      </View>
      <Text class="text-[13px] leading-[18px] font-semibold text-foreground">
        {props.message.subject}
      </Text>
      <Text
        class="text-[12px] leading-[16px] text-muted-foreground"
        style={{ numberOfLines: expanded() ? 0 : 3 }}
      >
        {body()}
      </Text>
      <If when={props.actions}>
        {(actions) => (
          <If when={props.message.target}>
            {(target) => (
              <MessageActions
                client={actions().client}
                project={actions().project}
                nav={actions().nav}
                target={target()}
                testID={`${props.testID ?? `message-${props.message.id}`}-actions`}
              />
            )}
          </If>
        )}
      </If>
      <If when={long()}>
        <NshButton
          testID={
            props.testID != null ? `${props.testID}-toggle` : undefined
          }
          accessibilityLabel={expanded() ? "Show less" : "Show more"}
          onPress={() => expanded.set(!expanded())}
          class="self-start h-[20px] px-0"
        >
          <Text class="text-[12px] text-primary">
            {expanded() ? "Show less" : "Show more"}
          </Text>
        </NshButton>
      </If>
    </View>
  );
}

function kindStatus(
  kind: Message["kind"],
): "waiting" | "done" | "running" | "paused" | "idle" {
  switch (kind) {
    case "question":
      return "waiting";
    case "answer":
      return "done";
    case "handoff":
      return "running";
    case "contract_changed":
      return "paused";
    case "note":
      return "idle";
    default: {
      const _exhaustive: never = kind;
      return _exhaustive;
    }
  }
}
