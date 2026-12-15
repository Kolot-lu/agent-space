import { signal } from "nsh";
import {
  deleteProject,
  errorMessage,
  type DaemonClient,
} from "../../../api";
import type { Project, ProjectId } from "../../../generated";

export type RemoveProjectApis = {
  readonly deleteProject: (
    client: DaemonClient,
    project: ProjectId,
  ) => Promise<void>;
};

/**
 * Open / busy / error state for the Remove project confirmation sheet.
 */
export function createRemoveProjectController(options: {
  readonly client: DaemonClient;
  readonly getProject: () => Project;
  readonly onRemoved: () => void;
  readonly apis?: RemoveProjectApis;
}) {
  const open = signal(false);
  const busy = signal(false);
  const error = signal<string | null>(null);
  const deleteFn = options.apis?.deleteProject ?? deleteProject;

  function openSheet(): void {
    error.set(null);
    busy.set(false);
    open.set(true);
  }

  function closeSheet(): void {
    if (busy()) {
      return;
    }
    open.set(false);
    error.set(null);
  }

  async function confirmRemove(): Promise<void> {
    if (busy()) {
      return;
    }
    busy.set(true);
    error.set(null);
    const project = options.getProject();
    try {
      await deleteFn(options.client, project.id);
      open.set(false);
      busy.set(false);
      options.onRemoved();
    } catch (err) {
      error.set(errorMessage(err));
      busy.set(false);
    }
  }

  return {
    open,
    busy,
    error,
    openSheet,
    closeSheet,
    confirmRemove,
  };
}

export type RemoveProjectController = ReturnType<
  typeof createRemoveProjectController
>;
