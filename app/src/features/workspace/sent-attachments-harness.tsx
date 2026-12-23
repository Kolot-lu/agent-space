import { Text, View, signal } from "nsh";
import type { AttachmentCache } from "../../api";
import { createFakeDevice } from "../../shell/devices/fake-device";
import { SentAttachments } from "./sent-attachments";
import type { DownloadFiles } from "./laptop-files";

const HASH = "a".repeat(64);
const ATT = { id: "att-1", name: "report.pdf", mime: "application/pdf", kind: "other" as const, size: 5, created_at: 1 };

/**
 * A sent message's attachments on a remote or local device, with a fake daemon
 * that serves a 5-byte file and fake laptop files that record what was saved.
 */
export function SentAttachmentsHarness(props: { readonly device?: string }) {
  const saved = signal("");
  const fake = createFakeDevice({
    device: props.device,
    answer: (command) => {
      if (command.type === "begin_download") {
        return { type: "download", download: { download: "dl-1", name: ATT.name, size: 5, sha256: HASH } };
      }
      if (command.type === "download_chunk") {
        return { type: "download_chunk", data: "AQIDBAU=", eof: true };
      }
      return { type: "done" };
    },
  });
  const cache: AttachmentCache = {
    client: fake.client,
    getMeta: async () => [ATT],
    getImageSrc: async () => null,
  };
  const files: DownloadFiles = {
    pickSavePath: async (name) => `/Users/me/Downloads/${name}`,
    openPart: async () => ({ write: async () => undefined, close: async () => undefined }),
    sha256: async () => HASH,
    rename: async (from, to) => saved.set(`${from} -> ${to}`),
    remove: async () => undefined,
  };
  fake.client.start();
  setTimeout(() => fake.welcome(), 0);
  return (
    <View class="flex-1 bg-background p-4 gap-3">
      <SentAttachments
        ids={[ATT.id]}
        cache={cache}
        testID="sent"
        onOpenImage={() => undefined}
        downloadFiles={files}
      />
      <Text class="text-foreground text-[12px]" testID="saved">{saved()}</Text>
    </View>
  );
}
