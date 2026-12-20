import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { AppDialog, Button } from "../../ui";

export const RULES_DIALOG_FORM =
  "m-auto w-[520px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-lg";

export const RULES_DIALOG_NARROW =
  "m-auto w-[420px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-lg";

export type RulesDialogProps = {
  readonly open: boolean;
  readonly label: string;
  readonly class: string;
  readonly onClose: () => void;
  readonly children?: JSX.Element;
};

/**
 * Centered Rules dialog: fade, scrim, close via Escape / backdrop.
 */
export function RulesDialog(props: RulesDialogProps) {
  return (
    <AppDialog
      open={props.open}
      animation="fade"
      accessibilityLabel={props.label}
      onOpenChange={({ open: next }) => {
        if (!next) {
          props.onClose();
        }
      }}
      class={props.class}
    >
      {props.children}
    </AppDialog>
  );
}

export type RulesDialogTitleProps = {
  readonly title: string;
  readonly hint?: string;
  readonly error?: string | null;
  readonly errorTestID?: string;
};

/** Title, optional hint, and a daemon error under the title. */
export function RulesDialogTitle(props: RulesDialogTitleProps) {
  return (
    <View class="px-[18px] pt-4 pb-1.5 gap-1">
      <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
        {props.title}
      </Text>
      <If when={props.hint != null && props.hint !== ""}>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">
          {props.hint}
        </Text>
      </If>
      <If when={props.error != null && props.error !== ""}>
        <Text
          testID={props.errorTestID}
          class="text-[12px] leading-[16px] text-destructive"
        >
          {props.error ?? ""}
        </Text>
      </If>
    </View>
  );
}

export type RulesDialogFooterProps = {
  readonly cancelTestID: string;
  readonly onCancel: () => void;
  readonly saveLabel: string;
  readonly saveTestID: string;
  readonly busy?: boolean;
  readonly onSave: () => void;
};

/** Cancel + primary save row used by the add / edit and checks sheets. */
export function RulesDialogFooter(props: RulesDialogFooterProps) {
  return (
    <View class="flex-row justify-end gap-2 px-[18px] py-3 border-t border-border">
      <Button
        label="Cancel"
        testID={props.cancelTestID}
        onPress={props.onCancel}
      />
      <Button
        label={props.saveLabel}
        variant="primary"
        testID={props.saveTestID}
        busy={props.busy}
        onPress={props.onSave}
      />
    </View>
  );
}
