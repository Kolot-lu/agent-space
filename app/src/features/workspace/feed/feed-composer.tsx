import { Text, View, type JSX } from "nsh";
import type { DaemonClient } from "../../../api";
import type { AttachmentId, ProjectId } from "../../../generated";
import { AgentChatComposer } from "../agent-chat-composer";
import { ChatDropHost } from "../chat-drop-host";
import type { PickChatFilesFn } from "../pick-chat-files";

export type FeedComposerProps = {
  readonly client: DaemonClient;
  readonly projectId: ProjectId;
  readonly draft: string;
  readonly onDraft: (value: string) => void;
  readonly onSend: (
    text: string,
    attachments: readonly AttachmentId[],
  ) => void | Promise<void>;
  readonly sending: boolean;
  readonly sendingVisible: boolean;
  readonly working: boolean;
  readonly errorText: string | null;
  readonly onStop: () => void;
  readonly pickFiles?: PickChatFilesFn;
  readonly onBindDrop: (
    addPaths: (paths: readonly string[]) => Promise<void>,
  ) => void;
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
          working={props.working}
          onStop={props.onStop}
          pickFiles={props.pickFiles}
          onBindDrop={props.onBindDrop}
          testID="feed-composer"
          sendTestID="feed-send"
          stopTestID="feed-composer-stop"
          placeholder="Tell the coordinator what to change…"
          accessibilityLabel="Message the coordinator"
          targetName="coordinator"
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
