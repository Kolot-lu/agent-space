import { Text, View } from "nsh";
import { IconButton } from "./icon-button";

/** Progress of one attachment download, as the control shows it. */
export type AttachmentDownloadState =
  | { readonly phase: "downloading"; readonly percent: number | null }
  | { readonly phase: "saved" }
  | { readonly phase: "error"; readonly message: string };

export type AttachmentDownloadProps = {
  readonly name: string;
  readonly state: AttachmentDownloadState | null;
  readonly testID: string;
  readonly onPress: () => void;
};

/**
 * Download control for a sent attachment: an icon button, then `Downloading 42 %`,
 * `Saved` or the error next to it. The button stays after `Saved` and an error
 * so the file can be fetched again.
 */
export function AttachmentDownload(props: AttachmentDownloadProps) {
  const busy = () => props.state?.phase === "downloading";
  const status = () => {
    const state = props.state;
    if (state == null) {
      return "";
    }
    if (state.phase === "downloading") {
      return state.percent == null ? "Downloading…" : `Downloading ${state.percent} %`;
    }
    return state.phase === "saved" ? "Saved" : state.message;
  };
  return (
    <View class="flex-row items-center gap-1 flex-none">
      <If when={status() !== ""}>
        <Text
          testID={`${props.testID}-status`}
          class={`text-[11px] leading-[14px] ${props.state?.phase === "error" ? "text-destructive" : "text-fg-3"}`}
        >
          {status()}
        </Text>
      </If>
      <If when={!busy()}>
        <IconButton
          testID={props.testID}
          icon="download"
          accessibilityLabel={`Download ${props.name}`}
          variant="ghost"
          size="sm"
          onPress={props.onPress}
        />
      </If>
    </View>
  );
}
