import { Text, View } from "nsh";
import { Dialog } from "nsh/base";
import { Button } from "../../ui";
import type { OutdatedDaemonController } from "./controller";

export type OutdatedDaemonConfirmSheetProps = {
  readonly controller: OutdatedDaemonController;
};

/**
 * Confirms stopping busy agents before restarting an outdated daemon.
 */
export function OutdatedDaemonConfirmSheet(
  props: OutdatedDaemonConfirmSheetProps,
) {
  const controller = props.controller;
  const restarting = () => controller.isRestarting();
  const title = "Stop agents and restart?";

  return (
    <Dialog
      open={controller.confirmOpen()}
      animation="fade"
      role="alertdialog"
      accessibilityLabel={title}
      accessibilityDescription="Running agents will be stopped. You can continue each of them later; the coordinator continues with your next message."
      closeOnEscape={!restarting()}
      closeOnBackdropPress={!restarting()}
      onOpenChange={({ open: next }) => {
        if (!next) {
          controller.closeConfirm();
        }
      }}
      backdropClass="bg-foreground/40"
      class="m-auto w-[480px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <View testID="outdated-daemon-confirm" class="gap-3 p-4">
        <View class="gap-2">
          <Text
            testID="outdated-daemon-confirm-title"
            class="text-[15px] leading-[20px] font-semibold text-foreground"
          >
            {title}
          </Text>
          <Text
            testID="outdated-daemon-confirm-body"
            class="text-[13px] leading-[18px] text-muted-foreground"
          >
            Running agents will be stopped. You can continue each of them later;
            the coordinator continues with your next message.
          </Text>
        </View>
        <View class="flex-row justify-end gap-2 pt-1">
          <Button
            label="Cancel"
            testID="outdated-daemon-confirm-cancel"
            onPress={controller.closeConfirm}
            disabled={restarting()}
          />
          <Button
            label="Stop agents and restart"
            variant="danger"
            testID="outdated-daemon-confirm-restart"
            onPress={controller.confirmRestartNow}
            disabled={restarting()}
            busy={restarting()}
          />
        </View>
      </View>
    </Dialog>
  );
}
