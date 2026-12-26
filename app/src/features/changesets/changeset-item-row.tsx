import { Text, View } from "nsh";
import { Badge, Button, Chip, Icon } from "../../ui";
import type { ChangeItemDto } from "../../generated";
import { mapChangeItem, type ChangeItemAction } from "./change-item-map";

export type ChangesetItemRowProps = {
  readonly item: ChangeItemDto;
  readonly why: string;
  readonly acting: boolean;
  readonly onAction: (action: ChangeItemAction, index: number) => void;
};

/**
 * One review row: what, key chips, why, source, badge and actions.
 */
export function ChangesetItemRow(props: ChangesetItemRowProps) {
  const view = () => mapChangeItem(props.item);
  return (
    <View
      testID={`changeset-item-${props.item.index}`}
      class="flex-row flex-wrap items-start gap-3 px-3 py-2.5 border-b border-border"
    >
      <View class="flex-1 min-w-[240px] gap-1">
        <Text class="text-[13px] leading-[18px] font-semibold text-foreground">
          {view().label}
        </Text>
        <If when={view().secretKeys.length > 0}>
          <View
            testID={`changeset-item-${props.item.index}-keys`}
            class="flex-row flex-wrap gap-1"
          >
            <Each of={view().secretKeys} key={(name) => name}>
              {(name) => (
                <Chip
                  label={name()}
                  mono
                  testID={`changeset-secret-key-${name()}`}
                />
              )}
            </Each>
          </View>
        </If>
        <If when={view().iconFile}>
          {(file) => <IconPreview index={props.item.index} file={file()} />}
        </If>
        <If when={view().mismatches.length > 0}>
          <View
            testID={`changeset-item-${props.item.index}-mismatches`}
            class="gap-0.5 px-2.5 py-2 rounded-(--radius-panel) border border-border bg-surface-2"
          >
            <Text class="text-[11px] leading-[14px] font-semibold text-fg-3">
              Status does not match the code
            </Text>
            <Each of={[...view().mismatches]} key={(line) => line}>
              {(line) => (
                <Text class="text-[12px] leading-[16px] text-foreground">{line()}</Text>
              )}
            </Each>
          </View>
        </If>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">
          {props.why}
        </Text>
        <Text class="text-[12px] leading-[16px] font-mono text-fg-3">
          {view().source}
        </Text>
        <If when={view().error != null && view().error !== ""}>
          <Text
            testID={`changeset-item-${props.item.index}-error`}
            class="text-[12px] leading-[16px] text-destructive"
          >
            {view().error}
          </Text>
        </If>
      </View>
      <View class="flex-none items-end gap-1.5">
        <Badge
          status={view().badgeKind}
          label={view().badge}
          testID={`changeset-item-${props.item.index}-badge`}
        />
        <View class="flex-row flex-wrap justify-end gap-1">
          <Each of={[...view().actions]} key={(action) => action}>
            {(action) => (
              <Button
                label={actionLabel(action())}
                size="sm"
                variant={actionVariant(action())}
                disabled={props.acting}
                testID={`changeset-item-${props.item.index}-${action()}`}
                onPress={() => props.onAction(action(), props.item.index)}
              />
            )}
          </Each>
        </View>
      </View>
    </View>
  );
}

/** Which repo image becomes the icon, and where it shows. */
function IconPreview(props: { readonly index: number; readonly file: string }) {
  return (
    <View
      testID={`changeset-item-${props.index}-icon-preview`}
      class="flex-row items-center gap-2.5 self-start px-2.5 py-2 rounded-(--radius-panel) border border-border bg-surface-2"
    >
      <View class="size-8 items-center justify-center rounded-md bg-surface-3 border-[0.5px] border-line-2">
        <Icon name="file" size={14} color="muted-foreground" decorative />
      </View>
      <View class="gap-0.5">
        <Text class="text-[12px] leading-[16px] font-mono text-foreground">{props.file}</Text>
        <Text class="text-[11px] leading-[14px] text-fg-3">
          Shown in the sidebar and the project switcher
        </Text>
      </View>
    </View>
  );
}

function actionLabel(action: ChangeItemAction): string {
  if (action === "approve") {
    return "Approve";
  }
  if (action === "reject") {
    return "Reject";
  }
  if (action === "undo") {
    return "Undo";
  }
  return "Retry";
}

function actionVariant(
  action: ChangeItemAction,
): "primary" | "dangerOutline" | "ghost" | "default" {
  if (action === "approve") {
    return "primary";
  }
  if (action === "reject") {
    return "dangerOutline";
  }
  if (action === "undo") {
    return "ghost";
  }
  return "default";
}
