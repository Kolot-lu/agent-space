import {
  errorMessage,
  updateProject,
  type DaemonClient,
} from "../../api";
import type { Project } from "../../generated";
import { isAbsoluteStoragePath } from "./format";

type Writable<T> = {
  (): T;
  set: (value: T) => void;
};

export type LocationSignals = {
  readonly open: Writable<boolean>;
  readonly draft: Writable<string>;
  readonly error: Writable<string | null>;
  readonly tried: Writable<boolean>;
  readonly busy: Writable<boolean>;
  readonly toast: Writable<string | null>;
  readonly root: () => string;
};

/**
 * Change-location dialog actions: absolute-path check, then `update_project`.
 */
export function createLocationActions(options: {
  readonly signals: LocationSignals;
  readonly getClient: () => DaemonClient | null;
  readonly getProject: () => Project;
  readonly pickFolder?: (title?: string) => Promise<string | null>;
  readonly isAlive: () => boolean;
  readonly reload: () => Promise<void>;
}) {
  const s = options.signals;

  function openLocation(): void {
    s.open.set(true);
    s.tried.set(false);
    s.error.set(null);
    s.draft.set(s.root());
  }

  async function chooseFolder(): Promise<void> {
    if (options.pickFolder == null) {
      return;
    }
    const picked = await options.pickFolder("Storage location");
    if (picked != null && picked !== "") {
      s.draft.set(picked);
      s.error.set(null);
    }
  }

  async function saveLocation(): Promise<void> {
    s.tried.set(true);
    const path = s.draft().trim();
    if (!isAbsoluteStoragePath(path)) {
      s.error.set("Use an absolute path, like /Volumes/Data/kas/shop-api.");
      return;
    }
    const client = options.getClient();
    if (client == null) {
      s.error.set("Daemon unreachable");
      return;
    }
    s.busy.set(true);
    try {
      await updateProject(client, {
        id: options.getProject().id,
        storage_path: path,
      });
      if (!options.isAlive()) {
        return;
      }
      s.open.set(false);
      s.toast.set(`Moving storage to ${path}…`);
      await options.reload();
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

  return { openLocation, chooseFolder, saveLocation };
}
