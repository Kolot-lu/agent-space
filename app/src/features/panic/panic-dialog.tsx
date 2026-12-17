import { Text, View, keymap } from "nsh";
import { Dialog } from "nsh/base";
import { Button, Icon } from "../../ui";
import {
  formatAgentsPreviewLine,
  formatCommandsPreviewLine,
  isNothingToStop,
  type PanicPreviewView,
} from "./preview";

export type PanicDialogProps = {
  readonly open: boolean;
  /** Null while the preview is loading. */
  readonly preview: PanicPreviewView | null;
  readonly busy?: boolean;
  readonly error?: string | null;
  readonly onClose: () => void;
  readonly onConfirm: () => void;
};

/**
 * Confirm Panic: stop agent commands and pause agents (design AgentsPanic).
 */
export function PanicDialog(props: PanicDialogProps) {
  const isBusy = () => props.busy === true;
  const preview = () => props.preview;
  const empty = () => {
    const data = preview();
    return data != null && isNothingToStop(data);
  };

  return (
    <Dialog
      open={props.open}
      animation="fade"
      role="alertdialog"
      accessibilityLabel="Panic"
      closeOnEscape={!isBusy()}
      closeOnBackdropPress={!isBusy()}
      onOpenChange={({ open: next }) => {
        if (!next) {
          props.onClose();
        }
      }}
      backdropClass="bg-foreground/40"
      class="m-auto w-[500px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <View testID="panic-dialog" class="gap-0">
        <View class="flex-row gap-3 px-[18px] pt-[18px] pb-3">
          <View class="size-8 rounded-full items-center justify-center bg-destructive-soft flex-none">
            <Icon name="power" size={16} color="destructive" decorative />
          </View>
          <View class="flex-1 min-w-0 gap-1.5">
            <Text
              testID="panic-dialog-title"
              class="text-[15px] leading-[20px] font-semibold text-foreground"
            >
              Panic: stop all agent work?
            </Text>
            <Text class="text-[13px] leading-[18px] text-foreground">
              Kill all agent commands in all projects and pause all agents. Apps
              and sessions stay open.
            </Text>
          </View>
        </View>
        <If when={preview() == null}>
          <Text
            testID="panic-dialog-loading"
            class="pl-[62px] pr-[18px] pb-4 text-[13px] text-muted-foreground"
          >
            Loading…
          </Text>
        </If>
        <If when={preview() != null && empty()}>
          <Text
            testID="panic-dialog-empty"
            class="pl-[62px] pr-[18px] pb-4 text-[13px] text-muted-foreground"
          >
            Nothing to stop right now. No agent commands are running or queued,
            and no agents need pausing.
          </Text>
        </If>
        <If when={preview() != null && !empty()}>
          <View
            testID="panic-dialog-preview"
            class="pl-[62px] pr-[18px] pb-4 gap-1.5"
          >
            <PreviewRow
              testID="panic-dialog-commands"
              icon="kill"
              iconColor="destructive"
              text={formatCommandsPreviewLine(preview()!)}
            />
            <PreviewRow
              testID="panic-dialog-agents"
              icon="pause"
              iconColor="s-pause"
              text={formatAgentsPreviewLine(preview()!)}
            />
            <Text class="text-[13px] leading-[18px] text-fg-3">
              Commands you started yourself are not touched.
            </Text>
          </View>
        </If>
        <If when={props.error != null && props.error !== ""}>
          <Text
            testID="panic-dialog-error"
            class="px-[18px] pb-3 text-[13px] text-destructive"
          >
            {props.error}
          </Text>
        </If>
        <View class="flex-row items-center gap-2 px-[18px] py-3 border-t border-border">
          <Text class="flex-1 text-[12px] text-fg-3">
            {`Shortcut ${panicShortcutLabel()}`}
          </Text>
          <If when={empty()}>
            <Button
              label="Close"
              testID="panic-dialog-close"
              onPress={props.onClose}
              disabled={isBusy()}
            />
          </If>
          <If when={!empty()}>
            <Button
              label="Cancel"
              testID="panic-dialog-cancel"
              onPress={props.onClose}
              disabled={isBusy()}
            />
            <Button
              label="Kill all and pause"
              variant="danger"
              icon="power"
              testID="panic-dialog-confirm"
              onPress={props.onConfirm}
              disabled={isBusy() || preview() == null}
              busy={isBusy()}
            />
          </If>
        </View>
      </View>
    </Dialog>
  );
}

function PreviewRow(props: {
  readonly testID: string;
  readonly icon: "kill" | "pause";
  readonly iconColor: "destructive" | "s-pause";
  readonly text: string;
}) {
  return (
    <View testID={props.testID} class="flex-row items-start gap-1.5">
      <Icon name={props.icon} size={12} color={props.iconColor} decorative />
      <Text class="flex-1 text-[13px] leading-[18px] text-foreground">
        {props.text}
      </Text>
    </View>
  );
}

/** Prefer "Esc" over ⎋ — many UI fonts lack the escape glyph. */
function panicShortcutLabel(): string {
  return keymap.label("mod+shift+escape").replaceAll("⎋", "Esc");
}
