import { Text, View, type JSX } from "nsh";
import { AppDialog } from "./app-dialog";

export type AlertDialogProps = {
  readonly open: boolean;
  readonly title: string;
  readonly description: string;
  /** While true Escape and the backdrop do not close it. */
  readonly busy?: boolean;
  /** Escape / backdrop / close: the caller cancels. */
  readonly onDismiss: () => void;
  /** Extra content under the description (a checkbox, a list). */
  readonly children?: JSX.Element;
  /** The buttons, right-aligned, primary action last. */
  readonly actions: JSX.Element;
  readonly testID?: string;
};

/**
 * Centered confirmation dialog (title, description, optional content, action row) with the
 * theme scrim; for questions that need an answer before the app goes on.
 */
export function AlertDialog(props: AlertDialogProps) {
  const busy = () => props.busy === true;
  return (
    <AppDialog
      open={props.open}
      animation="fade"
      role="alertdialog"
      accessibilityLabel={props.title}
      accessibilityDescription={props.description}
      closeOnEscape={!busy()}
      closeOnBackdropPress={!busy()}
      onOpenChange={({ open }) => {
        if (!open) {
          props.onDismiss();
        }
      }}
      class="m-auto w-[480px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <View testID={props.testID} class="gap-3 p-4">
        <View class="gap-2">
          <Text
            testID={props.testID == null ? undefined : `${props.testID}-title`}
            class="text-[15px] leading-[20px] font-semibold text-foreground"
          >
            {props.title}
          </Text>
          <Text class="text-[13px] leading-[18px] text-muted-foreground">{props.description}</Text>
        </View>
        {props.children}
        <View class="flex-row flex-wrap justify-end gap-2 pt-1">{props.actions}</View>
      </View>
    </AppDialog>
  );
}
