import { Text, View } from "nsh";
import { AppDialog, Button } from "../../ui";
import type { McpController } from "./mcp-controller";

export type McpRemoveDialogProps = {
  readonly controller: McpController;
};

/** Confirms removing a stored MCP server. */
export function McpRemoveDialog(props: McpRemoveDialogProps) {
  const id = () => props.controller.removeId();
  return (
    <AppDialog
      open={id() != null}
      animation="fade"
      role="alertdialog"
      accessibilityLabel="Remove this MCP server?"
      onOpenChange={({ open }) => {
        if (!open) {
          props.controller.askRemove(null);
        }
      }}
      class="m-auto w-[420px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <View testID="mcp-remove-dialog" class="gap-3 p-4">
        <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
          {`Remove “${id() ?? ""}”?`}
        </Text>
        <Text class="text-[13px] leading-[18px] text-muted-foreground">
          Agents lose this server on the next launch.
        </Text>
        <View class="flex-row justify-end gap-2 pt-1">
          <Button
            label="Cancel"
            testID="mcp-remove-cancel"
            onPress={() => props.controller.askRemove(null)}
          />
          <Button
            label="Remove"
            variant="danger"
            testID="mcp-remove-confirm"
            onPress={() => {
              void props.controller.confirmRemove();
            }}
          />
        </View>
      </View>
    </AppDialog>
  );
}
