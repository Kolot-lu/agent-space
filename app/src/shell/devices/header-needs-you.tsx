import { signal } from "nsh";
import { AppDialog } from "../../ui";
import { CombinedNeedsYou } from "./combined-needs-you";
import type { DeviceSession } from "./device-session";
import type { NeedsYouItem } from "./needs-you";

/**
 * The one "Needs you" button of the header: it counts what waits in every project of every
 * connected device, like the app icon. When all of it is in the open project the press goes
 * straight there, otherwise it opens the combined list.
 */
export function createHeaderNeedsYou(options: {
  readonly devices: DeviceSession;
  /** The open project and its device, or null when no project is open. */
  readonly current: () => { readonly device: string; readonly project: string } | null;
  readonly openCurrent: () => void;
}) {
  const open = signal(false);
  return {
    open: () => open(),
    setOpen: (next: boolean) => open.set(next),
    count: (): number => options.devices.needsYou().length,
    press: (): void => {
      const here = options.current();
      const allHere =
        here != null &&
        options.devices
          .needsYou()
          .every((item) => item.device === here.device && item.project === here.project);
      if (allHere) {
        options.openCurrent();
      } else {
        open.set(true);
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
