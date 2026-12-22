import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { AppDialog, Banner } from "../../../ui";

export const EXPORT_DIALOG_CLASS =
  "mx-auto mb-auto mt-[52px] w-[520px] max-w-[94%] rounded-b-(--radius-panel) bg-card border border-border shadow-lg";

export const IMPORT_DIALOG_CLASS =
  "mx-auto mb-auto mt-[52px] w-[720px] max-w-[94%] max-h-[88%] rounded-b-(--radius-panel) bg-card border border-border shadow-lg";

export type ArchiveDialogProps = {
  readonly open: boolean;
  readonly label: string;
  readonly class: string;
  readonly onClose: () => void;
  readonly children?: JSX.Element;
};

/** Sheet that drops from the top of the window (export and import). */
export function ArchiveDialog(props: ArchiveDialogProps) {
  return (
    <AppDialog
      open={props.open}
      animation="fade"
      accessibilityLabel={props.label}
      onOpenChange={({ open: next }) => next || props.onClose()}
      class={props.class}
    >
      {props.children}
    </AppDialog>
  );
}

/** Title and one-line hint at the top of a sheet. */
export function ArchiveDialogTitle(props: {
  readonly title: string;
  readonly hint: string;
}) {
  return (
    <View class="px-[18px] pt-4 pb-1.5 gap-1">
      <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
        {props.title}
      </Text>
      <Text class="text-[12px] leading-[16px] text-muted-foreground">
        {props.hint}
      </Text>
    </View>
  );
}

/** Footer row: optional note on the left, buttons on the right. */
export function ArchiveDialogFooter(props: {
  readonly note?: string;
  readonly children?: JSX.Element;
}) {
  return (
    <View class="flex-row items-center justify-end gap-2 px-[18px] py-3 border-t border-border">
      <If when={props.note != null && props.note !== ""}>
        <Text class="flex-1 text-[12px] leading-[16px] text-fg-3">
          {props.note ?? ""}
        </Text>
      </If>
      {props.children}
    </View>
  );
}

/** Failure banner shown on top of a sheet step while `message()` has text. */
export function ArchiveError(props: {
  readonly id: string;
  readonly message: () => string | null;
}) {
  return (
    <If when={props.message() != null}>
      <Banner tone="fail" testID={props.id} class="rounded-(--radius) border border-s-fail/40">
        <Text class="flex-1 text-[13px] leading-[18px] text-foreground">
          {() => props.message() ?? ""}
        </Text>
      </Banner>
    </If>
  );
}
