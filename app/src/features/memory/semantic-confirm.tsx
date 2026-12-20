import { Text, View } from "nsh";
import { Dialog } from "nsh/base";
import type { SemanticModelInfo } from "../../generated";
import { Button, Icon, displayHomePath, formatByteSize } from "../../ui";

export type SemanticConfirmProps = {
  readonly open: boolean;
  readonly model: SemanticModelInfo | null;
  readonly busy?: boolean;
  readonly onClose: () => void;
  readonly onConfirm: () => void;
};

/**
 * Consent dialog before the local model is downloaded.
 */
export function SemanticConfirmDialog(props: SemanticConfirmProps) {
  const download = () => {
    const bytes = props.model?.download_bytes;
    if (bytes == null || bytes <= 0) {
      return "A local model, once";
    }
    return `${formatByteSize(bytes)}, once`;
  };
  const location = () => {
    const path = props.model?.location;
    if (path == null || path === "") {
      return "This computer";
    }
    return displayHomePath(path);
  };
  const diskFree = () => {
    const bytes = props.model?.disk_free_bytes;
    if (bytes == null) {
      return "—";
    }
    return formatByteSize(bytes);
  };
  return (
    <Dialog
      open={props.open}
      animation="fade"
      role="alertdialog"
      accessibilityLabel="Turn on semantic search"
      onOpenChange={({ open: next }) => {
        if (!next) {
          props.onClose();
        }
      }}
      backdropClass="bg-foreground/40"
      class="m-auto w-[460px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-lg"
    >
      <View testID="memory-sem-confirm" class="gap-0">
        <View class="px-[18px] pt-4 pb-1.5 gap-1">
          <Text
            testID="memory-sem-confirm-title"
            class="text-[15px] leading-[20px] font-semibold text-foreground"
          >
            Turn on semantic search?
          </Text>
          <Text class="text-[12px] leading-[16px] text-muted-foreground">
            For all projects on this computer. Agents can then search code by
            meaning, not only by words.
          </Text>
        </View>
        <View class="px-[18px] pt-2 pb-3.5 gap-2">
          <View class="gap-1.5">
            <ConfirmRow label="Download" value={download()} testID="memory-sem-confirm-size" />
            <ConfirmRow
              label="Stored in"
              value={location()}
              testID="memory-sem-confirm-location"
              mono
            />
            <ConfirmRow label="Disk free" value={diskFree()} testID="memory-sem-confirm-disk" />
          </View>
          <View class="flex-row items-center gap-1.5 px-[9px] py-[7px] rounded-(--radius) bg-surface-2">
            <Icon name="shield" size={12} color="fg-2" decorative />
            <Text class="text-[12px] leading-[16px] text-foreground">
              Runs on this computer. Nothing leaves it.
            </Text>
          </View>
          <Text class="text-[12px] leading-[16px] text-fg-3">
            Indexing then runs in the background and follows the device profile
            (pauses on battery).
          </Text>
        </View>
        <View class="flex-row justify-end gap-2 px-[18px] py-3 border-t border-border">
          <Button
            label="Cancel"
            testID="memory-sem-confirm-cancel"
            onPress={props.onClose}
          />
          <Button
            label="Download and turn on"
            variant="primary"
            testID="memory-sem-confirm-start"
            disabled={props.busy === true}
            busy={props.busy === true}
            onPress={props.onConfirm}
          />
        </View>
      </View>
    </Dialog>
  );
}

function ConfirmRow(props: {
  readonly label: string;
  readonly value: string;
  readonly testID: string;
  readonly mono?: boolean;
}) {
  return (
    <View class="flex-row gap-3">
      <Text class="w-[110px] flex-none text-[12px] leading-[16px] text-fg-3">
        {props.label}
      </Text>
      <Text
        testID={props.testID}
        class={[
          "flex-1 min-w-0 text-[12px] leading-[16px] text-foreground tabular-nums",
          props.mono === true ? "font-mono" : "",
        ].join(" ")}
      >
        {props.value}
      </Text>
    </View>
  );
}
