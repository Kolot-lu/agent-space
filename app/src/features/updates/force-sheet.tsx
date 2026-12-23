import { Text, View } from "nsh";
import { AppDialog, Button } from "../../ui";
import type { UpdatesController } from "./controller";

/** Asks before "Stop agents and update now" cancels running turns. */
export function ForceUpdateSheet(props: { readonly controller: UpdatesController }) {
  const controller = props.controller;
  return (
    <AppDialog
      open={controller.confirmForce()}
      animation="fade"
      role="alertdialog"
      accessibilityLabel="Stop agents and update"
      onOpenChange={({ open }) => {
        if (!open) {
          controller.cancelForce();
        }
      }}
      class="m-auto w-[460px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <View testID="update-force-confirm" class="gap-3 p-4">
        <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
          Stop agents and update?
        </Text>
        <Text class="text-[13px] leading-[18px] text-muted-foreground">
          Agents that are working now are stopped mid-turn. After the update, each one that can
          continue its session is resumed; the others stay stopped.
        </Text>
        <View class="flex-row justify-end gap-2">
          <Button label="Keep waiting" testID="update-force-cancel" onPress={controller.cancelForce} />
          <Button
            label="Stop agents and update"
            variant="danger"
            testID="update-force-confirm-button"
            onPress={() => void controller.confirmForceUpdate()}
          />
        </View>
      </View>
    </AppDialog>
  );
}
