import {
  createAttachmentCache,
  type DaemonClient,
} from "../../api";
import type { Agent, AttachmentId } from "../../generated";
import { Composer, type ComposerHandle } from "../../ui";
import { createComposerAttachments } from "./composer-attachments";
import {
  defaultPickChatFiles,
  type PickChatFilesFn,
} from "./pick-chat-files";

export type AgentChatComposerProps = {
  readonly agent: Agent;
  readonly client?: DaemonClient;
  readonly draft: string;
  readonly onDraft: (value: string) => void;
  readonly onSend: (
    text: string,
    attachments: readonly AttachmentId[],
  ) => void | Promise<void>;
  readonly disabled?: boolean;
  readonly sending?: boolean;
  readonly working?: boolean;
  readonly onStop?: () => void;
  readonly pickFiles?: PickChatFilesFn;
  readonly onBindDrop?: (
    addPaths: (paths: readonly string[]) => Promise<void>,
  ) => void;
  readonly onReady?: (handle: ComposerHandle) => void;
  readonly onBindPasteImage?: (
    paste: (bytes: Uint8Array, mime: string) => Promise<void>,
  ) => void;
};

/**
 * Agent chat composer with paste, pick, chips, and a file-drop overlay.
 */
export function AgentChatComposer(props: AgentChatComposerProps) {
  const cache =
    props.client != null ? createAttachmentCache(props.client) : null;
  const attachments = createComposerAttachments({
    client: () => props.client,
    project: () => props.agent.project_id,
    cache: () => cache,
  });
  const pickFiles = props.pickFiles ?? defaultPickChatFiles;
  const canAttach = () => props.client != null && props.disabled !== true;
  props.onBindDrop?.((paths) => attachments.addPaths(paths));
  props.onBindPasteImage?.((bytes, mime) =>
    attachments.addScreenshot(bytes, mime),
  );

  async function pick(): Promise<void> {
    if (!canAttach()) {
      return;
    }
    const paths = await pickFiles("Attach files");
    await attachments.addPaths(paths);
  }

  async function send(): Promise<void> {
    const ids = attachments.readyIds();
    await props.onSend(props.draft, ids);
    attachments.clear();
  }

  return (
    <>
      <Composer
        testID="workspace-send-input"
        sendTestID="workspace-send"
        stopTestID="workspace-composer-stop"
        value={props.draft}
        onChange={props.onDraft}
        onSend={() => void send()}
        placeholder="Message the agent"
        accessibilityLabel="Message the agent"
        targetName={props.agent.name}
        disabled={props.disabled}
        sending={props.sending}
        working={props.working}
        onStop={props.onStop}
        attachments={attachments.chips()}
        canSendAttachments={attachments.canSend()}
        onRemoveAttachment={(id) => attachments.remove(id)}
        onAttach={canAttach() ? () => void pick() : undefined}
        onReady={props.onReady}
        onPasteImage={
          canAttach()
            ? (bytes, mime) => attachments.addScreenshot(bytes, mime)
            : undefined
        }
        onPasteFiles={
          canAttach() ? (paths) => attachments.addPaths(paths) : undefined
        }
      />
    </>
  );
}
