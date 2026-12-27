import { errorMessage, setBuildBudget, type DaemonClient } from "../../api";

const GIB = 1024 * 1024 * 1024;

type Writable<T> = {
  (): T;
  set: (value: T) => void;
};

export type BuildBudgetSignals = {
  /** What the user typed; `null` shows the budget in force. */
  readonly draft: Writable<string | null>;
  readonly error: Writable<string | null>;
  readonly busy: Writable<boolean>;
};

/** A positive number of GB as bytes; `null` for zero, empty or anything else. */
export function parseBudgetGb(text: string): number | null {
  const trimmed = text.trim();
  if (!/^\d+([.,]\d+)?$/.test(trimmed)) {
    return null;
  }
  const bytes = Math.round(Number(trimmed.replace(",", ".")) * GIB);
  return Number.isSafeInteger(bytes) && bytes > 0 ? bytes : null;
}

/** Budget in force as the text of the GB input. */
export function budgetGbText(bytes: number): string {
  return String(Math.round((bytes / GIB) * 10) / 10);
}

/** Saves or resets the device budget for build output, then reloads. */
export function createBuildBudgetActions(options: {
  readonly signals: BuildBudgetSignals;
  readonly getClient: () => DaemonClient | null;
  readonly isAlive: () => boolean;
  readonly reload: () => Promise<void>;
}) {
  const s = options.signals;

  async function send(bytes: number | null): Promise<void> {
    const client = options.getClient();
    if (client == null) {
      s.error.set("Daemon unreachable");
      return;
    }
    s.error.set(null);
    s.busy.set(true);
    try {
      await setBuildBudget(client, bytes);
      if (!options.isAlive()) {
        return;
      }
      await options.reload();
      s.draft.set(null);
    } catch (caught) {
      if (options.isAlive()) {
        s.error.set(errorMessage(caught));
      }
    } finally {
      if (options.isAlive()) {
        s.busy.set(false);
      }
    }
  }

  return {
    setDraft(value: string): void {
      s.draft.set(value);
      s.error.set(null);
    },
    /** `shown` is the input text, typed or not. */
    async save(shown: string): Promise<void> {
      const bytes = parseBudgetGb(shown);
      if (bytes == null) {
        s.error.set("Enter a number of GB above zero.");
        return;
      }
      await send(bytes);
    },
    useDefault: () => send(null),
  };
}
