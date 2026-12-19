import { View } from "nsh";
import { AttachmentChip, type ComposerAttachmentChip } from "./attachment-chip";

/**
 * Wrapping row of pending attachment chips above the composer editor.
 */
export function AttachmentChipRow(props: {
  readonly testID: string;
  readonly chips: readonly ComposerAttachmentChip[];
  readonly onRemove?: (id: string) => void;
}) {
  return (
    <If when={props.chips.length > 0}>
      <View class="flex-row flex-wrap gap-2 px-2 pt-2">
        <Each
          of={[...props.chips]}
          key={(chip: ComposerAttachmentChip) => chip.id}
        >
          {(chip) => (
            <AttachmentChip
              chip={chip()}
              testID={`${props.testID}-att-${chip().id}`}
              onRemove={() => props.onRemove?.(chip().id)}
            />
          )}
        </Each>
      </View>
    </If>
  );
}
