import { Text, View } from "nsh";
import { Dialog } from "nsh/base";
import { Button, TextInput } from "../../ui";
import { FieldError } from "../settings/field-error";
import type { StorageController } from "./controller";
import { formatStorageSize } from "./format";

export type ChangeLocationDialogProps = {
  readonly projectName: string;
  readonly totalBytes: number;
  readonly controller: StorageController;
};

/**
 * Dialog that sets `storage_path` after an absolute-path check.
 */
export function ChangeLocationDialog(props: ChangeLocationDialogProps) {
  const controller = props.controller;
  return (
    <Dialog
      open={controller.locationOpen()}
      animation="fade"
      accessibilityLabel="Change storage location"
      onOpenChange={({ open }) => {
        if (!open) {
          controller.closeLocation();
        }
      }}
      backdropClass="bg-foreground/40"
      class="m-auto w-[480px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <View testID="storage-location-dialog" class="gap-3 p-4">
        <View class="gap-1">
          <Text class="text-[15px] font-semibold text-foreground">
            Change storage location
          </Text>
          <Text class="text-[13px] text-muted-foreground">
            {`Where ${props.projectName} keeps agents’ worktrees and caches. Items are moved; agents pause during the move.`}
          </Text>
        </View>
        <Text class="text-[12px] font-medium text-foreground">Folder</Text>
        <View class="flex-row gap-2">
          <TextInput
            value={controller.locationDraft()}
            testID="storage-location-input"
            accessibilityLabel="Storage folder"
            class={[
              "flex-1 font-mono",
              controller.locationError() != null ? "border-destructive" : "",
            ].join(" ")}
            onChange={controller.setLocationDraft}
          />
          <Button
            label="Choose…"
            testID="storage-location-choose"
            onPress={() => {
              void controller.chooseFolder();
            }}
          />
        </View>
        <FieldError
          testID="storage-location-error"
          message={controller.locationError()}
        />
        <Text class="text-[12px] text-fg-3">
          {`Needs about ${formatStorageSize(props.totalBytes)} free there. Default: `}
          <Text class="font-mono">{"<project>/.kas"}</Text>
        </Text>
        <View class="flex-row justify-end gap-2 pt-1">
          <Button
            label="Cancel"
            testID="storage-location-cancel"
            onPress={controller.closeLocation}
          />
          <Button
            label="Move here"
            variant="primary"
            testID="storage-location-move"
            disabled={controller.busy()}
            onPress={() => {
              void controller.saveLocation();
            }}
          />
        </View>
      </View>
    </Dialog>
  );
}
