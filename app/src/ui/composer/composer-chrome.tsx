import { Text, View, token, type JSX } from "nsh";
import { Button as NshButton } from "nsh/base";
import { Button } from "../button";
import { IconButton } from "../icon-button";
import { LongPasteChipView } from "./long-paste-chip";
import type { LongPasteChip } from "./value";

export type ComposerChromeProps = {
  readonly testID: string;
  readonly sendTestID: string;
  readonly stopTestID: string;
  readonly targetName: string;
  readonly showStop: boolean;
  readonly sendEnabled: boolean;
  readonly sending: boolean;
  readonly longPastes: readonly LongPasteChip[];
  readonly codePastePlain: string | null;
  readonly onToggleLongPaste: (id: string) => void;
  readonly onRemoveLongPaste: (id: string) => void;
  readonly onStop: () => void;
  readonly onSend: () => void;
  readonly onUndoCodePaste: () => void;
  readonly onAttach?: () => void;
  readonly toolbar?: JSX.Element;
};

/**
 * Composer toolbar, long-paste chips, and footer hints under the editor.
 */
export function ComposerChrome(props: ComposerChromeProps) {
  return (
    <>
      <If when={props.longPastes.length > 0}>
        <View class="gap-1.5 px-2 pb-2">
          <Each of={[...props.longPastes]} key={(paste: LongPasteChip) => paste.id}>
            {(paste) => (
              <LongPasteChipView
                paste={paste()}
                testID={`${props.testID}-long-${paste().id}`}
                onToggle={() => props.onToggleLongPaste(paste().id)}
                onRemove={() => props.onRemoveLongPaste(paste().id)}
              />
            )}
          </Each>
        </View>
      </If>
      <View class="flex-row items-center gap-2 px-2 py-1.5 border-t border-border min-h-[36px]">
        <If when={props.onAttach != null}>
          <IconButton
            testID={`${props.testID}-attach`}
            icon="paperclip"
            accessibilityLabel="Attach files"
            variant="ghost"
            size="sm"
            onPress={() => props.onAttach?.()}
          />
        </If>
        {props.toolbar}
        <View class="flex-1 min-w-0" />
        <If when={props.showStop}>
          <NshButton
            testID={props.stopTestID}
            accessibilityLabel={`Stop ${props.targetName}`}
            onPress={props.onStop}
            class="size-(--control-h) rounded-(--radius-panel) border border-foreground bg-foreground items-center justify-center self-start p-0 shadow-sm"
          >
            <View class="h-2.5 w-2.5 rounded-[2px] bg-background" />
          </NshButton>
        </If>
        <NshButton
          testID={props.sendTestID}
          accessibilityLabel="Send"
          disabled={!props.sendEnabled}
          busy={props.sending}
          onPress={props.onSend}
          class={
            props.sendEnabled
              ? "h-(--control-h) px-2.5 rounded-(--radius-panel) border border-transparent bg-primary items-center justify-center self-start shadow-sm"
              : "h-(--control-h) px-2.5 rounded-(--radius-panel) border border-border bg-muted items-center justify-center self-start"
          }
        >
          <Text
            class="text-[13px] font-normal"
            style={{
              color: props.sendEnabled
                ? token("primary-foreground")
                : token("muted-foreground"),
            }}
          >
            Send
          </Text>
        </NshButton>
      </View>
    </>
  );
}

/**
 * Notes below the composer card (code-paste undo, working / Enter hints).
 */
export function ComposerFooter(props: {
  readonly testID: string;
  readonly targetName: string;
  readonly showStop: boolean;
  readonly notice: string | null;
  readonly codePastePlain: string | null;
  readonly onUndoCodePaste: () => void;
}) {
  return (
    <>
      <If when={props.codePastePlain != null}>
        <View class="flex-row items-center gap-1 px-0.5">
          <Text
            testID={`${props.testID}-code-paste-note`}
            class="text-[11px] leading-[14px] text-fg-3"
          >
            Pasted as a code block ·
          </Text>
          <Button
            label="Paste as plain text"
            variant="ghost"
            size="sm"
            testID={`${props.testID}-paste-plain`}
            onPress={props.onUndoCodePaste}
          />
        </View>
      </If>
      <If when={props.notice != null}>
        <Text
          testID={`${props.testID}-notice`}
          class="px-0.5 text-[11px] leading-[14px] text-fg-2"
          accessibilityLiveRegion="polite"
        >
          {props.notice ?? ""}
        </Text>
      </If>
      <If when={props.notice == null && props.showStop}>
        <View class="flex-row items-center gap-1.5 px-0.5">
          <View class="h-2 w-2 rounded-full bg-s-run" />
          <Text
            testID={`${props.testID}-working-hint`}
            class="text-[11px] leading-[14px] text-fg-2"
          >
            {`${props.targetName} is working · Enter sends now or queues · Esc or Stop to interrupt`}
          </Text>
        </View>
      </If>
      <If when={props.notice == null && !props.showStop}>
        <Text
          testID={`${props.testID}-hint`}
          class="px-0.5 text-[11px] leading-[14px] text-fg-3"
        >
          Enter to send · Shift+Enter for a new line
        </Text>
      </If>
    </>
  );
}
