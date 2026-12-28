import { Text, View, type JSX } from "nsh";
import type { DaemonClient } from "../../../api";
import type { ProjectId } from "../../../generated";
import {
  AgentChatComposer,
  type AgentChatComposerProps,
} from "../agent-chat-composer";
import { ChatDropHost } from "../chat-drop-host";

export type FeedComposerProps = Pick<
  AgentChatComposerProps,
  | "draft"
  | "onDraft"
  | "onSend"
  | "sending"
  | "working"
  | "onStop"
  | "pickFiles"
  | "onBindDrop"
  | "agents"
  | "toolbar"
  | "queueAgentId"
  | "sendBlocked"
> & {
  readonly client: DaemonClient;
  readonly projectId: ProjectId;
  readonly sendingVisible: boolean;
  readonly errorText: string | null;
};

/**
 * Sending hint, send error, and the coordinator composer with attachments.
 */
export function FeedComposer(props: FeedComposerProps) {
  return (
    <View class="flex-none">
      <If when={props.sendingVisible}>
        <Text
          testID="feed-sending"
          class="px-5 pb-2 text-[12px] font-mono text-muted-foreground flex-none"
        >
          sending…
        </Text>
      </If>
      <If when={props.errorText != null && props.errorText !== ""}>
        <Text
          testID="feed-send-error"
          class="px-5 pb-2 text-[13px] text-destructive flex-none"
        >
          {props.errorText}
        </Text>
      </If>
      <View class="px-5 py-3 border-t border-border flex-none">
        <AgentChatComposer
          projectId={props.projectId}
          client={props.client}
          draft={props.draft}
          onDraft={props.onDraft}
          onSend={props.onSend}
          sending={props.sending}
          sendBlocked={props.sendBlocked}
          working={props.working}
          queueAgentId={props.queueAgentId}
          onStop={props.onStop}
          pickFiles={props.pickFiles}
          onBindDrop={props.onBindDrop}
          testID="feed-composer"
          sendTestID="feed-send"
          stopTestID="feed-composer-stop"
          placeholder="Tell the coordinator what to change…"
          accessibilityLabel="Message the coordinator"
          targetName="coordinator"
          agents={props.agents}
          toolbar={props.toolbar}
        />
      </View>
    </View>
  );
}

/**
 * Drop target around the Feed column.
 */
export function FeedDropHost(props: {
  readonly enabled: boolean;
  readonly onDropPaths: (paths: readonly string[]) => void;
  readonly children?: JSX.Element;
}) {
  return (
    <ChatDropHost
      enabled={props.enabled}
      targetName="coordinator"
      onDropPaths={props.onDropPaths}
    >
      {props.children}
    </ChatDropHost>
  );
}
