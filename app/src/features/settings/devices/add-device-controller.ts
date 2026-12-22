import { signal } from "nsh";
import { errorMessage, parsePairLink, type DeviceOps } from "../../../api";
import type { DeviceRecord } from "../../../generated";
import {
  buildFromDraft,
  emptyDraft,
  type ConnectMethod,
  type TransportDraft,
} from "./devices-model";

/** A pasted pair link fills the endpoint id and relay fields. */
function fillFromLink(link: string | undefined): Partial<TransportDraft> {
  const parsed = link == null ? null : parsePairLink(link.trim());
  if (parsed == null || !parsed.ok) {
    return {};
  }
  return {
    ...(parsed.link.endpointId != null ? { endpointId: parsed.link.endpointId } : {}),
    ...(parsed.link.relay != null ? { relay: parsed.link.relay } : {}),
  };
}

export type AddStep = 1 | 2 | 3;

export type AddDeviceController = {
  readonly open: () => boolean;
  readonly step: () => AddStep;
  readonly draft: () => TransportDraft;
  readonly busy: () => boolean;
  readonly error: () => string | null;
  /** The device returned by `AddDevice` (step 3). */
  readonly added: () => DeviceRecord | null;
  readonly name: () => string;
  readonly show: () => void;
  readonly close: () => void;
  readonly pickMethod: (method: ConnectMethod) => void;
  readonly edit: (patch: Partial<TransportDraft>) => void;
  readonly setName: (name: string) => void;
  readonly back: () => void;
  /** Step 1 → 2, step 2 → pair (3), step 3 → save the name and close. */
  readonly next: () => Promise<void>;
};

export type AddDeviceCallbacks = {
  readonly onAdded: (device: DeviceRecord) => void;
  readonly onRenamed: (device: DeviceRecord) => void;
};

/** Three-step "Add device" flow over `AddDevice` / `RenameDevice`. */
export function createAddDeviceController(
  ops: DeviceOps,
  callbacks: AddDeviceCallbacks,
): AddDeviceController {
  const open = signal(false);
  const step = signal<AddStep>(1);
  const draft = signal<TransportDraft>(emptyDraft());
  const busy = signal(false);
  const error = signal<string | null>(null);
  const added = signal<DeviceRecord | null>(null);
  const name = signal("");

  const reset = (): void => {
    step.set(1);
    draft.set(emptyDraft());
    error.set(null);
    added.set(null);
    name.set("");
  };

  const pair = async (): Promise<void> => {
    const built = buildFromDraft(draft(), true);
    if (!built.ok) {
      error.set(built.error);
      return;
    }
    busy.set(true);
    error.set(null);
    try {
      const device = await ops.add(built.name, built.transport, built.code);
      added.set(device);
      name.set(device.name);
      callbacks.onAdded(device);
      step.set(3);
    } catch (caught) {
      error.set(errorMessage(caught));
    } finally {
      busy.set(false);
    }
  };

  const finish = async (): Promise<void> => {
    const device = added();
    const label = name().trim();
    if (device != null && label !== "" && label !== device.name) {
      busy.set(true);
      try {
        callbacks.onRenamed(await ops.rename(device.id, label));
      } catch (caught) {
        error.set(errorMessage(caught));
        return;
      } finally {
        busy.set(false);
      }
    }
    open.set(false);
    reset();
  };

  return {
    open,
    step,
    draft,
    busy,
    error,
    added,
    name,
    show: () => {
      reset();
      open.set(true);
    },
    close: () => {
      if (!busy()) {
        open.set(false);
        reset();
      }
    },
    pickMethod: (method) => draft.set({ ...draft(), method }),
    edit: (patch) => {
      error.set(null);
      draft.set({ ...draft(), ...patch, ...fillFromLink(patch.link) });
    },
    setName: name.set,
    back: () => {
      error.set(null);
      step.set(1);
    },
    next: async () => {
      if (step() === 1) {
        step.set(2);
      } else if (step() === 2) {
        await pair();
      } else {
        await finish();
      }
    },
  };
}
