import { AlertDialog, Button } from "../../ui";
import type { OutdatedDaemonController } from "./controller";

export type OutdatedDaemonConfirmSheetProps = {
  readonly controller: OutdatedDaemonController;
};

/**
 * Confirms stopping running work before restarting an outdated daemon.
 */
export function OutdatedDaemonConfirmSheet(
  props: OutdatedDaemonConfirmSheetProps,
) {
  const controller = props.controller;
  const restarting = () => controller.isRestarting();

  return (
    <AlertDialog
      open={controller.confirmOpen()}
      title="Stop running work and restart?"
      description="Running agents, commands and merges will be stopped. You can continue each agent later; the coordinator continues with your next message."
      busy={restarting()}
      onDismiss={controller.closeConfirm}
      testID="outdated-daemon-confirm"
      actions={
        <>
          <Button
            label="Cancel"
            testID="outdated-daemon-confirm-cancel"
            onPress={controller.closeConfirm}
            disabled={restarting()}
          />
          <Button
            label="Stop and restart"
            variant="danger"
            testID="outdated-daemon-confirm-restart"
            onPress={controller.confirmRestartNow}
            disabled={restarting()}
            busy={restarting()}
          />
        </>
      }
    />
  );
}
