import { Image, Text, View, effect, signal } from "nsh";
import type { AttachmentCache } from "../../api";
import type { AttachmentDto } from "../../generated";
import { shotCaption } from "./format";

export type GalleryProps = {
  readonly shots: readonly AttachmentDto[];
  readonly cache: AttachmentCache;
  readonly onOpen: (shot: AttachmentDto, src: string) => void;
};

/** Splits `items` into rows of `size`. */
function rowsOf<T>(items: readonly T[], size: number): T[][] {
  const rows: T[][] = [];
  for (let i = 0; i < items.length; i += size) {
    rows.push(items.slice(i, i + size));
  }
  return rows;
}

/**
 * "Latest screenshots": two-column thumbnails with `:<port> · HH:MM` captions;
 * a click hands the image to the lightbox. Renders nothing without shots.
 */
export function Gallery(props: GalleryProps) {
  const srcs = signal<Readonly<Record<string, string>>>({});

  effect(() => {
    const cache = props.cache;
    for (const shot of props.shots) {
      void cache.getImageSrc(shot.id).then((src) => {
        if (src != null) {
          srcs.set({ ...srcs(), [shot.id]: src });
        }
      });
    }
  });

  return (
    <If when={props.shots.length > 0}>
      <View testID="preview-gallery" class="gap-2">
        <Text class="text-[11px] font-semibold uppercase tracking-wider text-fg-3">
          Latest screenshots
        </Text>
        <Each of={rowsOf(props.shots, 2)} key={(row: AttachmentDto[]) => row.map((s) => s.id).join()}>
          {(row) => (
            <View class="flex-row gap-2">
              <Each of={row()} key={(shot: AttachmentDto) => shot.id}>
                {(shot) => (
                  <View class="flex-1 min-w-0 gap-1">
                    <View
                      testID={`preview-shot-${shot().id}`}
                      accessibilityLabel={`Open screenshot ${shot().name}`}
                      class="rounded-(--radius-sm) border border-line-2 bg-surface-2 overflow-hidden"
                      style={{ aspectRatio: 4 / 3 }}
                      onPress={() => {
                        const src = srcs()[shot().id];
                        if (src != null) {
                          props.onOpen(shot(), src);
                        }
                      }}
                    >
                      <If when={srcs()[shot().id] != null}>
                        <Image
                          src={srcs()[shot().id]!}
                          class="w-full h-full"
                          style={{ objectFit: "cover" }}
                        />
                      </If>
                    </View>
                    <Text
                      testID={`preview-shot-caption-${shot().id}`}
                      class="text-[12px] leading-[16px] text-fg-3"
                    >
                      {shotCaption(shot())}
                    </Text>
                  </View>
                )}
              </Each>
              <If when={row().length === 1}>
                <View class="flex-1" />
              </If>
            </View>
          )}
        </Each>
      </View>
    </If>
  );
}
