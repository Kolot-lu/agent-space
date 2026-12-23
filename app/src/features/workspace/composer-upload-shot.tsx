import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { base64ToBytes } from "../../api";
import type { LaptopFiles } from "../../api";
import { createFakeDevice } from "../../shell/devices/fake-device";
import { AttachmentChipRow } from "../../ui/composer";
import { createComposerAttachments } from "./composer-attachments";

const SIZE = 100;
const CHUNK = 42;
const ATT = { id: "att-1", name: "trace.log", mime: "text/plain", kind: "other" as const, size: SIZE, created_at: 1 };

/** Composer chips of a remote device; the second chunk waits for the Release button. */
function ComposerUploadShot() {
  const log = signal<readonly string[]>([]);
  let received = 0;
  let release: () => void = () => undefined;
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  const upload = () => ({ type: "upload" as const, upload: { upload: "up-1", received, chunk_bytes: CHUNK } });
  const fake = createFakeDevice({
    device: "dev-vps",
    answer: (command) => {
      log.set([...log(), command.type]);
      if (command.type === "upload_chunk") {
        received += base64ToBytes(command.data).length;
        return upload();
      }
      if (command.type === "begin_upload") {
        return upload();
      }
      if (command.type === "finish_upload") {
        return { type: "attachment", attachment: ATT };
      }
      return { type: "done" };
    },
  });
  const files: LaptopFiles = {
    size: async () => SIZE,
    open: async () => ({
      source: {
        size: SIZE,
        sha256: "c".repeat(64),
        read: async (offset, len) => {
          if (offset > 0) {
            await gate;
          }
          return new Uint8Array(len);
        },
      },
      close: async () => undefined,
    }),
  };
  const atts = createComposerAttachments({
    client: () => fake.client,
    project: () => "p1",
    cache: () => null,
    files,
  });
  fake.client.start();
  setTimeout(() => fake.welcome(), 0);
  return (
    <View class="flex-1 bg-background gap-3 p-4">
      <AttachmentChipRow testID="composer" chips={atts.chips()} onRemove={(id) => atts.remove(id)} />
      <View class="flex-row gap-3">
        <Text class="text-foreground text-[12px]" testID="add" onPress={() => void atts.addPath("/Users/me/trace.log")}>Add file</Text>
        <Text class="text-foreground text-[12px]" testID="release" onPress={() => release()}>Release</Text>
      </View>
      <Text class="text-foreground text-[12px]" testID="can-send">{atts.canSend() ? "can send" : "cannot send"}</Text>
      <Text class="text-foreground text-[12px]" testID="log">{log().join(",")}</Text>
    </View>
  );
}

mount(() => (
  <Window id="composer-upload-shot">
    <ComposerUploadShot />
  </Window>
));
