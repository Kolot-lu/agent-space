import { signal } from "nsh";
import { errorMessage, type ForwardOps } from "../../api";
import type { ForwardRecord } from "../../generated";

/**
 * Forwards of one remote device, by the device's server port.
 *
 * `show()` lists and follows `forwards_changed` of that device; `hide()` stops following.
 * Row actions keep a busy flag and the sidecar's message per port.
 */
export function createForwardsStore(ops: ForwardOps, device: string) {
  const records = signal<readonly ForwardRecord[]>([]);
  const busy = signal<Readonly<Record<number, boolean>>>({});
  const errors = signal<Readonly<Record<number, string>>>({});
  let generation = 0;
  let unsubscribe: (() => void) | null = null;

  const setFlag = <T>(map: Readonly<Record<number, T>>, port: number, value: T | null) => {
    const { [port]: _old, ...rest } = map;
    return value == null ? rest : { ...rest, [port]: value };
  };

  async function refresh(token: number): Promise<void> {
    try {
      const list = await ops.listForwards(device);
      if (token === generation) {
        records.set(list);
      }
    } catch {
      // The rows keep their last known state; the next event or tab open retries.
    }
  }

  function show(): void {
    hide();
    const token = generation;
    unsubscribe = ops.onForwardsChanged((changed) => {
      if (changed === device) {
        void refresh(token);
      }
    });
    void refresh(token);
  }

  function hide(): void {
    generation += 1;
    unsubscribe?.();
    unsubscribe = null;
  }

  const forwardOf = (port: number): ForwardRecord | undefined =>
    records().find((r) => r.remote_port === port && (r.state !== "closed" || r.error != null));

  async function run(port: number, action: () => Promise<void>): Promise<void> {
    const token = generation;
    busy.set(setFlag(busy(), port, true));
    errors.set(setFlag(errors(), port, null));
    try {
      await action();
    } catch (err) {
      if (token === generation) {
        errors.set(setFlag(errors(), port, errorMessage(err)));
      }
    } finally {
      if (token === generation) {
        busy.set(setFlag(busy(), port, null));
      }
    }
  }

  /** Forwards `port`; the new record shows at once, later states arrive by event. */
  const open = (port: number): Promise<void> =>
    run(port, async () => {
      const record = await ops.openForward(device, port);
      records.set([...records().filter((r) => r.local_port !== record.local_port), record]);
    });

  /** Stops the forward of `port`. */
  const close = (port: number): Promise<void> =>
    run(port, async () => {
      const record = forwardOf(port);
      if (record == null) {
        return;
      }
      await ops.closeForward(device, record.local_port);
      records.set(records().filter((r) => r.local_port !== record.local_port));
    });

  return { records, busy, errors, forwardOf, show, hide, open, close };
}

export type ForwardsStore = ReturnType<typeof createForwardsStore>;
