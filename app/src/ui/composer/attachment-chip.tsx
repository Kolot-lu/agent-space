import { Image, Text, View } from "nsh";
import { Icon } from "../icons";
import { IconButton } from "../icon-button";

export type ComposerAttachmentChip = {
  readonly id: string;
  readonly name: string;
  readonly sizeLabel: string;
  readonly kind: "image" | "file";
  readonly previewSrc?: string | null;
  readonly uploading?: boolean;
  /** Whole percent of a chunked upload; omitted or `null` shows `Uploading…`. */
  readonly progressPercent?: number | null;
  readonly error?: string | null;
};

export type AttachmentChipProps = {
  readonly chip: ComposerAttachmentChip;
  readonly testID: string;
  readonly onRemove: () => void;
};

/**
 * Composer chip for one pending attachment: thumbnail or file icon, name,
 * size, busy/error, and a remove control.
 */
export function AttachmentChip(props: AttachmentChipProps) {
  const chip = () => props.chip;
  const sizeText = () => {
    if (chip().uploading === true) {
      const percent = chip().progressPercent;
      return percent == null ? "Uploading…" : `Uploading ${percent} %`;
    }
    return chip().sizeLabel;
  };
  return (
    <View class="flex-col gap-0.5 max-w-[280px]">
      <View
        testID={props.testID}
        class="flex-row items-center gap-2 rounded-(--radius-panel) bg-surface-2 px-1 py-1"
      >
        <If when={chip().kind === "image" && chip().previewSrc != null}>
          <Image
            src={chip().previewSrc!}
            class="w-10 h-[30px] rounded-(--radius-sm) border border-line-2 flex-none"
            style={{ width: 40, height: 30, objectFit: "cover" }}
          />
        </If>
        <If when={chip().kind !== "image" || chip().previewSrc == null}>
          <View class="px-1">
            <Icon name="file" size={16} color="fg-2" decorative />
          </View>
        </If>
        <View class="flex-col gap-0 min-w-0 flex-1">
          <Text class="text-[12.5px] leading-[16px] font-semibold text-foreground truncate">
            {chip().name}
          </Text>
          <Text class="text-[11px] leading-[14px] text-fg-3">{sizeText()}</Text>
        </View>
        <IconButton
          testID={`${props.testID}-remove`}
          icon="x"
          accessibilityLabel={`Remove ${chip().name}`}
          variant="ghost"
          size="sm"
          onPress={props.onRemove}
        />
      </View>
      <If when={chip().error != null && chip().error !== ""}>
        <Text
          testID={`${props.testID}-error`}
          class="text-[11px] leading-[14px] text-destructive px-0.5"
        >
          {chip().error}
        </Text>
      </If>
    </View>
  );
}
