import { Text, View } from "nsh";
import type { StorageItem } from "../../generated";
import { Banner, Button, TextInput } from "../../ui";
import type { StorageController } from "./controller";
import { keepReasonOf, needsTypedConfirm, storageItemName } from "./format";

export type ConfirmBannerProps = {
  readonly item: StorageItem;
  readonly controller: StorageController;
  readonly typed: boolean;
};

/**
 * Inline danger confirm; typed when the keep reason is dirty or unmerged.
 */
export function ConfirmBanner(props: ConfirmBannerProps) {
  const item = props.item;
  const name = storageItemName(item.rel_path);
  const copy = confirmCopy(item);
  const matched = () => props.controller.typedText().trim() === name;
  return (
    <Banner
      tone="fail"
      testID={`storage-confirm-${item.id}`}
      accessibilityLabel={`Confirm remove ${item.rel_path}`}
      class={
        props.typed
          ? "rounded-(--radius) border flex-col items-stretch"
          : "rounded-(--radius) border"
      }
      actions={
        props.typed ? undefined : (
          <View class="flex-row gap-1.5">
            <Button
              label="Cancel"
              size="sm"
              testID="storage-confirm-cancel"
              onPress={props.controller.cancelConfirm}
            />
            <Button
              label="Remove"
              size="sm"
              variant="danger"
              testID="storage-confirm-remove"
              onPress={() => {
                void props.controller.runCleanup(
                  { item: item.id },
                  needsTypedConfirm(item),
                );
              }}
            />
          </View>
        )
      }
    >
      <View class="gap-2">
        <Text class="text-[13px] leading-[18px] text-foreground">
          <Text class="font-semibold">{copy.title}</Text>
          {` ${copy.text}`}
        </Text>
        <If when={props.typed}>
          <View class="flex-row items-center gap-2 flex-wrap">
            <Text class="text-[12px] text-foreground">
              {`Type `}
              <Text class="font-mono font-semibold">{name}</Text>
              {` to confirm`}
            </Text>
            <TextInput
              value={props.controller.typedText()}
              testID="storage-typed-input"
              accessibilityLabel={`Type ${name} to confirm`}
              class="w-[200px] font-mono"
              onChange={props.controller.setTypedText}
            />
            <View class="flex-1" />
            <Button
              label="Cancel"
              size="sm"
              testID="storage-confirm-cancel"
              onPress={props.controller.cancelConfirm}
            />
            <Button
              label="Remove worktree"
              size="sm"
              variant="danger"
              testID="storage-typed-remove"
              disabled={!matched()}
              onPress={() => props.controller.confirmTyped(item)}
            />
          </View>
        </If>
      </View>
    </Banner>
  );
}

function confirmCopy(item: StorageItem): { title: string; text: string } {
  const reason = keepReasonOf(item);
  if (reason === "unmerged") {
    return {
      title: "This worktree has unmerged commits.",
      text: "They will be lost. Nested caches are removed too.",
    };
  }
  if (reason === "uncommitted") {
    return {
      title: "This worktree has uncommitted files.",
      text: "They will be lost.",
    };
  }
  return {
    title: `Remove ${item.rel_path}?`,
    text: "This item is kept. Removing it cannot be undone.",
  };
}
