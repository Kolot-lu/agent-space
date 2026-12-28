import { signal } from "nsh";
import { AppDialog } from "../../ui";
import { CombinedNeedsYou } from "./combined-needs-you";
import type { DeviceSession } from "./device-session";
import type { NeedsYouItem } from "./needs-you";

/**
 * The one "Needs you" button of the header. With a remote device it counts every device
 * and opens the combined list; without one it is the open project's.
 */
export function createHeaderNeedsYou(options: {
  readonly devices: DeviceSession;
  readonly localCount: () => number;
  readonly openLocal: () => void;
}) {
  const open = signal(false);
  return {
    open: () => open(),
    setOpen: (next: boolean) => open.set(next),
    count: (): number =>
      options.devices.hasRemote() ? options.devices.needsYou().length : options.localCount(),
    press: (): void => {
      if (options.devices.hasRemote()) {
        open.set(true);
      } else {
        options.openLocal();
      }
    },
  };
}

export function CombinedNeedsYouDialog(props: {
  readonly header: ReturnType<typeof createHeaderNeedsYou>;
  readonly devices: DeviceSession;
  readonly onOpenItem: (item: NeedsYouItem) => void;
}) {
  return (
    <AppDialog
      open={props.header.open()}
      animation="fade"
      accessibilityLabel="Needs you"
      onOpenChange={({ open }) => props.header.setOpen(open)}
      class="m-auto w-[560px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm p-4"
    >
      <CombinedNeedsYou
        items={props.devices.needsYou()}
        onOpen={(item) => {
          props.header.setOpen(false);
          props.onOpenItem(item);
        }}
      />
    </AppDialog>
  );
}
