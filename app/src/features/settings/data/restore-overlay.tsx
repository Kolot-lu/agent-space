import { Text } from "nsh";
import { Dialog } from "nsh/base";
import { LoadingIndicator, Panel } from "../../../ui";

export type RestoreOverlayProps = {
  readonly open: boolean;
  readonly label: string | null;
};

/**
 * Blocking overlay while the daemon restarts after a restore.
 */
export function RestoreOverlay(props: RestoreOverlayProps) {
  const label = () => props.label ?? "the selected backup";
  return (
    <Dialog
      open={props.open}
      animation="fade"
      role="alertdialog"
      accessibilityLabel="Restoring backup"
      closeOnEscape={false}
      closeOnBackdropPress={false}
      backdropClass="bg-foreground/40"
      class="m-auto w-[360px] max-w-[92%]"
    >
      <Panel
        elevated
        testID="data-restore-overlay"
        class="px-[26px] py-[22px] gap-2.5 items-center"
      >
        <LoadingIndicator testID="data-restore-spinner" />
        <Text class="text-[15px] leading-[20px] font-semibold text-foreground text-center">
          Restoring backup…
        </Text>
        <Text class="text-[13px] leading-[18px] text-muted-foreground text-center">
          {() =>
            `Agent Space is restarting with the backup from ${label()}. Your current data was saved as a backup first.`
          }
        </Text>
      </Panel>
    </Dialog>
  );
}
