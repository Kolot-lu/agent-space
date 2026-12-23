import { Clipboard, Text, View, effect, openUrl, signal, untracked } from "nsh";
import {
  createAttachmentCache,
  isRemoteClient,
  type AttachmentCache,
  type DaemonClient,
} from "../../api";
import type { AgentId, AttachmentDto } from "../../generated";
import { Button, ImageLightbox } from "../../ui";
import { copyableAddress, sortServers } from "./format";
import { Gallery } from "./gallery";
import { ServerRow } from "./server-row";
import { createPreviewStore } from "./store";

export type PreviewPanelProps = {
  readonly client: DaemonClient;
  readonly agent: AgentId;
  /** The Preview tab is showing; the daemon is only watched while it is. */
  readonly active: boolean;
  /** Name of the remote device, shown in addresses; unused on this device. */
  readonly deviceName?: string;
  /** This client may only read, so Screenshot is disabled. */
  readonly viewOnly?: boolean;
  /** Opens a page in the system browser; tests inject a recorder. */
  readonly onOpenUrl?: (url: string) => void;
  /** Puts text on the clipboard; tests inject a recorder. */
  readonly onCopyText?: (text: string) => void;
  /** Shared thumbnail cache; one is made when omitted. */
  readonly cache?: AttachmentCache;
};

/**
 * Preview tab of an agent: detected servers with Open / Copy / Screenshot,
 * and the latest screenshots. Live while `active`.
 */
export function PreviewPanel(props: PreviewPanelProps) {
  const store = createPreviewStore(props.client);
  const cache = props.cache ?? createAttachmentCache(props.client);
  const opened = signal<{ readonly shot: AttachmentDto; readonly src: string } | null>(null);
  const remote = () => isRemoteClient(props.client);
  const context = () => ({ remote: remote(), deviceName: props.deviceName });

  effect(() => {
    const agent = props.agent;
    if (!props.active) {
      store.hide();
      return;
    }
    untracked(() => void store.show(agent));
    return () => store.hide();
  });

  const open = (port: number) => {
    const url = `http://localhost:${port}`;
    if (props.onOpenUrl != null) {
      props.onOpenUrl(url);
    } else {
      void openUrl(url).catch(() => undefined);
    }
  };
  const copy = (text: string) => {
    if (props.onCopyText != null) {
      props.onCopyText(text);
    } else {
      void Clipboard.writeText(text).catch(() => undefined);
    }
  };

  return (
    <View testID="preview-panel" class="gap-[18px]">
      <View class="gap-2">
        <Text class="text-[11px] font-semibold uppercase tracking-wider text-fg-3">
          Servers · detected
        </Text>
        <If when={store.error() != null}>
          <View testID="preview-error" class="gap-1.5">
            <Text class="text-[12px] leading-[16px] text-destructive">{store.error()}</Text>
            <Button
              label="Retry"
              size="sm"
              testID="preview-retry"
              onPress={() => void store.retry()}
              class="self-start"
            />
          </View>
        </If>
        <If when={store.error() == null && !store.loading() && store.servers().length === 0}>
          <Text testID="preview-empty" class="text-[12px] leading-[18px] text-muted-foreground">
            No servers yet. When this agent starts a dev server, it shows up here.
          </Text>
        </If>
        <Each of={sortServers(store.servers())} key={(s) => `${s.pid}:${s.port}`}>
          {(server) => (
            <ServerRow
              server={server()}
              address={context()}
              viewOnly={props.viewOnly === true}
              busy={store.capturing() === server().port}
              locked={store.capturing() != null}
              error={store.captureErrors()[server().port]}
              onOpen={() => open(server().port)}
              onCopy={() => copy(copyableAddress(server(), context()))}
              onShot={() => void store.capture(server().port)}
            />
          )}
        </Each>
      </View>
      <Gallery
        shots={store.shots()}
        cache={cache}
        onOpen={(shot, src) => opened.set({ shot, src })}
      />
      <ImageLightbox
        testID="preview-lightbox"
        open={opened() != null}
        src={opened()?.src ?? null}
        caption={opened()?.shot.name ?? ""}
        onClose={() => opened.set(null)}
      />
    </View>
  );
}
