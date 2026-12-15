import { Text, View } from "nsh";
import { Dialog } from "nsh/base";
import { Button } from "../../../ui";
import { FieldError } from "../field-error";
import { middleTruncatePath } from "./middle-truncate-path";
import type { RemoveProjectController } from "./remove-project-controller";

export type RemoveProjectSheetProps = {
  readonly name: string;
  readonly root: string;
  readonly controller: RemoveProjectController;
};

/**
 * Confirmation dialog before removing a project from Kolot Agent Space.
 */
export function RemoveProjectSheet(props: RemoveProjectSheetProps) {
  const sheet = props.controller;
  const title = () => `Remove “${props.name}”?`;
  const rootLabel = () => middleTruncatePath(props.root);
  const isBusy = () => sheet.busy();

  return (
    <Dialog
      open={sheet.open()}
      animation="fade"
      role="alertdialog"
      accessibilityLabel={title()}
      accessibilityDescription={`Nothing in ${rootLabel()} is changed or deleted.`}
      closeOnEscape={!isBusy()}
      closeOnBackdropPress={!isBusy()}
      onOpenChange={({ open: next }) => {
        if (!next) {
          sheet.closeSheet();
        }
      }}
      backdropClass="bg-foreground/40"
      class="m-auto w-[480px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <View testID="remove-project-sheet" class="gap-3 p-4">
        <View class="gap-2">
          <Text
            testID="remove-project-sheet-title"
            class="text-[15px] leading-[20px] font-semibold text-foreground"
          >
            {title()}
          </Text>
          <Text class="text-[13px] leading-[18px] text-muted-foreground">
            Running agents are stopped. Agents, tasks, messages and history are
            deleted from Kolot Agent Space.
          </Text>
          <Text
            testID="remove-project-sheet-files"
            class="text-[13px] leading-[18px] text-muted-foreground"
          >
            {`Nothing in ${rootLabel()} is changed or deleted. Agent branches stay in the repository. Agent worktrees with uncommitted changes are kept.`}
          </Text>
        </View>
        <FieldError testID="remove-project-error" message={sheet.error()} />
        <View class="flex-row justify-end gap-2 pt-1">
          <Button
            label="Cancel"
            testID="remove-project-cancel"
            onPress={sheet.closeSheet}
            disabled={isBusy()}
          />
          <Button
            label="Remove project"
            variant="danger"
            testID="remove-project-confirm"
            onPress={() => {
              void sheet.confirmRemove();
            }}
            disabled={isBusy()}
            busy={isBusy()}
          />
        </View>
      </View>
    </Dialog>
  );
}
