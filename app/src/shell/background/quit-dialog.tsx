import { Text, signal } from "nsh";
import { AlertDialog, Button, Checkbox } from "../../ui";
import type { BackgroundSession } from "./controller";
import { workSummary } from "../../features/settings";

export type QuitDialogProps = {
  readonly background: Pick<BackgroundSession, "quitDialog" | "quitting" | "answerQuit">;
};

/**
 * Asked on quit while an app-started daemon has work (agents, commands, merges): keep it running
 * in the background, stop it and quit, or stay. "Remember my choice" stores the answer.
 */
export function QuitDialog(props: QuitDialogProps) {
  const background = props.background;
  const remember = signal(false);
  const busy = () => background.quitting();
  const title = () => {
    const prompt = background.quitDialog();
    return prompt == null ? "" : workSummary(prompt.work);
  };
  const answer = (choice: "keep" | "stop" | "cancel") =>
    void background.answerQuit(choice, remember());

  return (
    <AlertDialog
      open={background.quitDialog() != null}
      title={title()}
      description="Kept work finishes in the background; the app shows it when you open it again. Stopped agents can be continued later."
      busy={busy()}
      onDismiss={() => answer("cancel")}
      testID="quit-dialog"
      actions={
        <>
          <Button
            label="Cancel"
            testID="quit-dialog-cancel"
            onPress={() => answer("cancel")}
            disabled={busy()}
          />
          <Button
            label="Stop and quit"
            variant="danger"
            testID="quit-dialog-stop"
            onPress={() => answer("stop")}
            disabled={busy()}
          />
          <Button
            label="Keep running in background"
            variant="primary"
            testID="quit-dialog-keep"
            onPress={() => answer("keep")}
            disabled={busy()}
            busy={busy()}
          />
        </>
      }
    >
      <Checkbox
        checked={remember()}
        onChange={(checked) => remember.set(checked)}
        disabled={busy()}
        testID="quit-dialog-remember"
        accessibilityLabel="Remember my choice"
      >
        <Text class="text-[13px] text-foreground">Remember my choice</Text>
      </Checkbox>
    </AlertDialog>
  );
}
