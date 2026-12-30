import { Text, View, signal } from "nsh";
import { AppDialog, Button, TextInput } from "../../ui";

export type KillSheetProps = {
  readonly open: boolean;
  readonly argv: string;
  /** What the command is for, as the rows show it. */
  readonly headline?: string;
  /** Who started it, "agent · task". */
  readonly byline?: string;
  readonly busy?: boolean;
  readonly onClose: () => void;
  readonly onConfirm: (reason: string | undefined) => void;
};

/**
 * Confirm kill with an optional reason.
 */
export function KillSheet(props: KillSheetProps) {
  const reason = signal("");
  const isBusy = () => props.busy === true;

  function close(): void {
    reason.set("");
    props.onClose();
  }

  function confirm(): void {
    const trimmed = reason().trim();
    props.onConfirm(trimmed === "" ? undefined : trimmed);
  }

  return (
    <AppDialog
      open={props.open}
      animation="fade"
      role="alertdialog"
      accessibilityLabel={`Kill ${props.argv}?`}
      closeOnEscape={!isBusy()}
      closeOnBackdropPress={!isBusy()}
      onOpenChange={({ open: next }) => {
        if (!next) {
          close();
        }
      }}
      class="m-auto w-[480px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <View testID="kill-command-sheet" class="gap-3 p-4">
        <View class="gap-1.5">
          <Text
            testID="kill-command-title"
            class="text-[15px] leading-[20px] font-semibold text-foreground"
          >
            Kill this command?
          </Text>
          <If when={props.headline != null && props.headline !== ""}>
            <Text
              testID="kill-command-headline"
              class="text-[13px] leading-[18px] font-medium text-foreground"
            >
              {props.headline ?? ""}
            </Text>
          </If>
          <Text class="text-[13px] leading-[18px] font-mono text-muted-foreground">
            {props.argv}
          </Text>
          <If when={props.byline != null && props.byline !== ""}>
            <Text testID="kill-command-byline" class="text-[12px] leading-[16px] text-muted-foreground">
              {props.byline ?? ""}
            </Text>
          </If>
          <Text class="text-[13px] leading-[18px] text-muted-foreground">
            The process tree is stopped. The agent is told why, when a reason is
            given.
          </Text>
        </View>
        <View class="gap-1.5">
          <Text class="text-[12px] font-medium text-fg-2">Reason (optional)</Text>
          <TextInput
            testID="kill-command-reason"
            value={reason()}
            onChange={(value) => reason.set(value)}
            accessibilityLabel="Kill reason"
            placeholder="Stuck, too much RAM, …"
          />
        </View>
        <View class="flex-row justify-end gap-2 pt-1">
          <Button
            label="Cancel"
            testID="kill-command-cancel"
            onPress={close}
            disabled={isBusy()}
          />
          <Button
            label="Kill"
            variant="danger"
            icon="kill"
            testID="kill-command-confirm"
            onPress={confirm}
            disabled={isBusy()}
            busy={isBusy()}
          />
        </View>
      </View>
    </AppDialog>
  );
}
