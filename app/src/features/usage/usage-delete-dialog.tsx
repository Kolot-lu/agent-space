import { Text, View } from "nsh";
import { AppDialog, Button } from "../../ui";

export type UsageDeleteDialogProps = {
  readonly open: boolean;
  readonly onCancel: () => void;
  readonly onConfirm: () => void;
};

/** Confirms deleting a standing budget. */
export function UsageDeleteDialog(props: UsageDeleteDialogProps) {
  return (
    <AppDialog
      open={props.open}
      animation="fade"
      role="alertdialog"
      accessibilityLabel="Delete this budget?"
      onOpenChange={({ open }) => {
        if (!open) {
          props.onCancel();
        }
      }}
      class="m-auto w-[420px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <View testID="usage-delete-dialog" class="gap-3 p-4">
        <Text class="text-[15px] font-semibold text-foreground">
          Delete this budget?
        </Text>
        <View class="flex-row justify-end gap-2 pt-1">
          <Button
            label="Cancel"
            testID="usage-delete-cancel"
            onPress={props.onCancel}
          />
          <Button
            label="Delete"
            variant="danger"
            testID="usage-delete-confirm"
            onPress={props.onConfirm}
          />
        </View>
      </View>
    </AppDialog>
  );
}
