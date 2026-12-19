import { signal } from "nsh";
import type { AttachmentDto } from "../../generated";
import { formatAttachmentClock, formatByteSize } from "../../ui";

export type LightboxState = {
  readonly src: string;
  readonly caption: string;
};

/**
 * Lightbox open state for a sent image thumbnail.
 */
export function createActivityLightbox() {
  const current = signal<LightboxState | null>(null);

  function open(item: AttachmentDto, src: string, at: number): void {
    current.set({
      src,
      caption: `${item.name} · ${formatByteSize(item.size)} · You · ${formatAttachmentClock(at)}`,
    });
  }

  function close(): void {
    current.set(null);
  }

  return { current, open, close };
}
