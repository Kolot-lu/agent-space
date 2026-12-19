import type { JSX } from "nsh";
import { View, signal } from "nsh";
import { DropOverlay } from "../../ui";
import { dropPreviewFromUris } from "./chat-drop";

/**
 * File-drop target around an agent chat: overlay while dragging, paths on drop.
 */
export function ChatDropHost(props: {
  readonly enabled: boolean;
  readonly targetName: string;
  readonly onDropPaths: (paths: readonly string[]) => void;
  readonly previewDrop?: {
    readonly fileCount: number;
    readonly names: readonly string[];
  };
  readonly children?: JSX.Element;
}) {
  const dropping = signal(false);
  const dropNames = signal<readonly string[]>([]);
  const dropCount = signal(0);
  const overlay = () => dropping() || props.previewDrop != null;
  const overlayCount = () => props.previewDrop?.fileCount ?? dropCount();
  const overlayNames = () => props.previewDrop?.names ?? dropNames();

  return (
    <View
      testID="workspace-chat-drop"
      class="flex-1 min-h-0 relative"
      onFileDragEnter={(event) => {
        if (!props.enabled) {
          return;
        }
        const preview = dropPreviewFromUris(event.uris);
        dropCount.set(preview.paths.length || event.uris.length);
        dropNames.set(preview.names);
        dropping.set(true);
      }}
      onFileDragLeave={() => dropping.set(false)}
      onFileDrop={(event) => {
        dropping.set(false);
        if (!props.enabled) {
          return;
        }
        props.onDropPaths(dropPreviewFromUris(event.uris).paths);
      }}
    >
      {props.children}
      <If when={overlay()}>
        <DropOverlay
          fileCount={overlayCount()}
          names={overlayNames()}
          targetName={props.targetName}
        />
      </If>
    </View>
  );
}
