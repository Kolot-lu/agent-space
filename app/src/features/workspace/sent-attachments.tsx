import { Image, Text, View, effect, signal } from "nsh";
import { isRemoteClient, type AttachmentCache } from "../../api";
import type { AttachmentDto, AttachmentId } from "../../generated";
import {
  AttachmentDownload,
  Icon,
  formatByteSize,
  type AttachmentDownloadState,
} from "../../ui";
import { downloadAttachment } from "./download-attachment";
import { laptopDownloadFiles, type DownloadFiles } from "./laptop-files";

export type SentAttachmentsProps = {
  readonly ids: readonly AttachmentId[];
  readonly cache: AttachmentCache;
  readonly testID: string;
  readonly onOpenImage: (item: AttachmentDto, src: string) => void;
  /** Laptop file operations for downloads; tests inject fakes. */
  readonly downloadFiles?: DownloadFiles;
};

/**
 * Thumbnails and file chips under a sent user message.
 */
export function SentAttachments(props: SentAttachmentsProps) {
  const items = signal<readonly AttachmentDto[]>([]);
  const thumbs = signal<Readonly<Record<string, string>>>({});
  const downloads = signal<Readonly<Record<string, AttachmentDownloadState>>>({});
  // Files of a remote device are not on this laptop; local ones already are.
  const remote = () => isRemoteClient(props.cache.client);

  function setDownload(id: string, state: AttachmentDownloadState | null): void {
    const { [id]: _previous, ...rest } = downloads();
    downloads.set(state == null ? rest : { ...rest, [id]: state });
  }

  function download(item: AttachmentDto): void {
    void downloadAttachment(
      props.cache.client,
      item,
      props.downloadFiles ?? laptopDownloadFiles,
      (state) => setDownload(item.id, state),
    );
  }

  const control = (item: AttachmentDto) => (
    <If when={remote()}>
      <AttachmentDownload
        testID={`${props.testID}-download-${item.id}`}
        name={item.name}
        state={downloads()[item.id] ?? null}
        onPress={() => download(item)}
      />
    </If>
  );

  effect(() => {
    const ids = props.ids;
    const cache = props.cache;
    if (ids.length === 0) {
      items.set([]);
      return;
    }
    let cancelled = false;
    void cache.getMeta(ids).then((loaded) => {
      if (!cancelled) {
        items.set(loaded);
      }
    });
    return () => {
      cancelled = true;
    };
  });

  effect(() => {
    const cache = props.cache;
    for (const item of items()) {
      if (item.kind !== "image") {
        continue;
      }
      void cache.getImageSrc(item.id).then((src) => {
        if (src == null) {
          return;
        }
        thumbs.set({ ...thumbs(), [item.id]: src });
      });
    }
  });

  return (
    <If when={items().length > 0}>
      <View testID={props.testID} class="gap-1.5 items-end">
        <Each of={[...items()]} key={(item: AttachmentDto) => item.id}>
          {(item) => (
            <If
              when={item().kind === "image"}
              else={
                <View class="flex-row items-center gap-1.5">
                  {control(item())}
                  <View
                    testID={`${props.testID}-file-${item().id}`}
                    class="flex-row items-center gap-1.5 rounded-(--radius-panel) border border-line bg-surface-2 px-2 py-1"
                  >
                    <Icon name="file" size={12} color="foreground" decorative />
                    <Text class="text-[12px] leading-[16px] text-foreground">
                      {`${item().name} · ${formatByteSize(item().size)}`}
                    </Text>
                  </View>
                </View>
              }
            >
              <View class="flex-row items-end gap-1.5">
              {control(item())}
              <View
                testID={`${props.testID}-thumb-${item().id}`}
                accessibilityLabel={`Open image ${item().name}`}
                class="w-[168px] h-[112px] rounded-(--radius-panel) border border-line-2 bg-surface-2 overflow-hidden"
                onPress={() => {
                  const src = thumbs()[item().id];
                  if (src != null) {
                    props.onOpenImage(item(), src);
                  }
                }}
              >
                <If when={thumbs()[item().id] != null}>
                  <Image
                    src={thumbs()[item().id]!}
                    class="w-full h-full"
                    style={{ width: 168, height: 112, objectFit: "cover" }}
                  />
                </If>
              </View>
              </View>
            </If>
          )}
        </Each>
      </View>
    </If>
  );
}
