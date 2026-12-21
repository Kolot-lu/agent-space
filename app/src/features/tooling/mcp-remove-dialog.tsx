import { Text, View } from "nsh";
import { AppDialog, Button } from "../../ui";
import type { McpController } from "./mcp-controller";

export type ToolingRemoveDialogProps = {
  readonly open: boolean;
  readonly name: string;
  readonly detail: string;
  readonly testID: string;
  readonly cancelTestID: string;
  readonly confirmTestID: string;
  readonly onCancel: () => void;
  readonly onConfirm: () => void;
};

export type McpRemoveDialogProps = {
  readonly controller: McpController;
};

/** Confirms removing a stored MCP server or skill. */
export function ToolingRemoveDialog(props: ToolingRemoveDialogProps) {
  return (
    <AppDialog
      open={props.open}
      animation="fade"
      role="alertdialog"
      accessibilityLabel={`Remove “${props.name}”?`}
      onOpenChange={({ open }) => {
        if (!open) {
          props.onCancel();
        }
      }}
      class="m-auto w-[420px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <View testID={props.testID} class="gap-3 p-4">
        <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
          {`Remove “${props.name}”?`}
        </Text>
        <Text class="text-[13px] leading-[18px] text-muted-foreground">
          {props.detail}
        </Text>
        <View class="flex-row justify-end gap-2 pt-1">
          <Button
            label="Cancel"
            testID={props.cancelTestID}
            onPress={props.onCancel}
          />
          <Button
            label="Remove"
            variant="danger"
            testID={props.confirmTestID}
            onPress={props.onConfirm}
          />
        </View>
      </View>
    </AppDialog>
  );
}

/** Confirms removing a stored MCP server. */
export function McpRemoveDialog(props: McpRemoveDialogProps) {
  return (
    <ToolingRemoveDialog
      open={props.controller.removeId() != null}
      name={props.controller.removeId() ?? ""}
      detail="Agents lose this server on the next launch."
      testID="mcp-remove-dialog"
      cancelTestID="mcp-remove-cancel"
      confirmTestID="mcp-remove-confirm"
      onCancel={() => props.controller.askRemove(null)}
      onConfirm={() => {
        void props.controller.confirmRemove();
      }}
    />
  );
}
