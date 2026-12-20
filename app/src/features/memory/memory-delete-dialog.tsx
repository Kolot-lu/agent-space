import { Text, View } from "nsh";
import { Dialog } from "nsh/base";
import { Button } from "../../ui";
import type { RecordsController } from "./records-controller";

export type MemoryDeleteDialogProps = {
  readonly controller: RecordsController;
};

/**
 * Confirms retiring the open memory record.
 */
export function MemoryDeleteDialog(props: MemoryDeleteDialogProps) {
  const controller = props.controller;
  const title = () => controller.record()?.title ?? "this record";
  return (
    <Dialog
      open={controller.deleteOpen()}
      animation="fade"
      role="alertdialog"
      accessibilityLabel="Delete record"
      onOpenChange={({ open: next }) => {
        if (!next) {
          controller.cancelDelete();
        }
      }}
      backdropClass="bg-foreground/40"
      class="m-auto w-[400px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-lg"
    >
      <View testID="memory-delete-dialog" class="gap-0">
        <View class="px-[18px] pt-4 pb-3 gap-1">
          <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
            Delete this record?
          </Text>
          <Text class="text-[12px] leading-[16px] text-muted-foreground">
            {title()} will be retired and dropped from search.
          </Text>
        </View>
        <View class="flex-row justify-end gap-2 px-[18px] py-3 border-t border-border">
          <Button
            label="Cancel"
            testID="memory-delete-cancel"
            onPress={() => controller.cancelDelete()}
          />
          <Button
            label="Delete"
            variant="danger"
            testID="memory-delete-confirm"
            busy={controller.saving()}
            onPress={() => void controller.confirmDelete()}
          />
        </View>
      </View>
    </Dialog>
  );
}
