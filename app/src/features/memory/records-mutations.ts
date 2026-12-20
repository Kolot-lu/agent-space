import type { Signal } from "nsh";
import {
  errorMessage,
  rememberMemoryRecord,
  retireMemoryRecord,
  supersedeMemoryRecord,
  type DaemonClient,
  type MemoryKind,
  type MemoryRecordView,
} from "../../api";
import type { ProjectId } from "../../generated";
import {
  emptyAddRecordDraft,
  hasAddRecordErrors,
  parseTags,
  validateAddRecord,
  type AddRecordDraft,
  type AddRecordErrors,
} from "./add-record-form";

export type RecordsMutationHost = {
  readonly getClient: () => DaemonClient | null;
  readonly getProjectId: () => ProjectId | null;
  readonly alive: () => boolean;
  readonly record: Signal<MemoryRecordView | null>;
  readonly selectedKey: Signal<string | null>;
  readonly recordError: Signal<string | null>;
  readonly editing: Signal<boolean>;
  readonly editBody: Signal<string>;
  readonly editError: Signal<string | null>;
  readonly saving: Signal<boolean>;
  readonly deleteOpen: Signal<boolean>;
  readonly addOpen: Signal<boolean>;
  readonly addDraft: Signal<AddRecordDraft>;
  readonly addErrors: Signal<AddRecordErrors>;
  readonly addSubmitError: Signal<string | null>;
  readonly runSearch: () => Promise<void>;
};

/**
 * Edit, delete and add-record commands for the Memory records controller.
 */
export function createRecordsMutations(host: RecordsMutationHost) {
  function startEdit(): void {
    const current = host.record();
    if (current == null) {
      return;
    }
    host.editBody.set(current.body);
    host.editError.set(null);
    host.editing.set(true);
  }

  function cancelEdit(): void {
    host.editing.set(false);
    host.editError.set(null);
  }

  async function saveEdit(): Promise<void> {
    const client = host.getClient();
    const projectId = host.getProjectId();
    const current = host.record();
    if (client == null || projectId == null || current == null || host.saving()) {
      return;
    }
    const body = host.editBody().trim();
    if (body === "") {
      host.editError.set("Enter a body.");
      return;
    }
    host.saving.set(true);
    host.editError.set(null);
    try {
      const next = await supersedeMemoryRecord(
        client,
        projectId,
        current.id,
        body,
      );
      if (!host.alive()) {
        return;
      }
      host.record.set(next);
      host.selectedKey.set(next.id);
      host.editing.set(false);
      await host.runSearch();
    } catch (caught) {
      if (host.alive()) {
        host.editError.set(errorMessage(caught));
      }
    } finally {
      if (host.alive()) {
        host.saving.set(false);
      }
    }
  }

  function askDelete(): void {
    host.deleteOpen.set(true);
  }

  function cancelDelete(): void {
    host.deleteOpen.set(false);
  }

  async function confirmDelete(): Promise<void> {
    const client = host.getClient();
    const projectId = host.getProjectId();
    const current = host.record();
    if (client == null || projectId == null || current == null || host.saving()) {
      return;
    }
    host.saving.set(true);
    try {
      await retireMemoryRecord(client, projectId, current.id);
      if (!host.alive()) {
        return;
      }
      host.deleteOpen.set(false);
      host.selectedKey.set(null);
      host.record.set(null);
      host.editing.set(false);
      await host.runSearch();
    } catch (caught) {
      if (host.alive()) {
        host.recordError.set(errorMessage(caught));
        host.deleteOpen.set(false);
      }
    } finally {
      if (host.alive()) {
        host.saving.set(false);
      }
    }
  }

  function openAdd(): void {
    host.addDraft.set(emptyAddRecordDraft());
    host.addErrors.set({});
    host.addSubmitError.set(null);
    host.addOpen.set(true);
  }

  function closeAdd(): void {
    host.addOpen.set(false);
  }

  function patchAdd(patch: Partial<AddRecordDraft>): void {
    host.addDraft.set({ ...host.addDraft(), ...patch });
  }

  async function submitAdd(): Promise<void> {
    const errors = validateAddRecord(host.addDraft());
    host.addErrors.set(errors);
    if (hasAddRecordErrors(errors)) {
      return;
    }
    const client = host.getClient();
    const projectId = host.getProjectId();
    if (client == null || projectId == null || host.saving()) {
      return;
    }
    host.saving.set(true);
    host.addSubmitError.set(null);
    try {
      const draft = host.addDraft();
      const next = await rememberMemoryRecord(client, {
        projectId,
        kind: draft.kind as MemoryKind,
        title: draft.title.trim(),
        body: draft.body.trim(),
        tags: parseTags(draft.tags),
      });
      if (!host.alive()) {
        return;
      }
      host.addOpen.set(false);
      host.record.set(next);
      host.selectedKey.set(next.id);
      await host.runSearch();
      host.selectedKey.set(next.id);
    } catch (caught) {
      if (host.alive()) {
        host.addSubmitError.set(errorMessage(caught));
      }
    } finally {
      if (host.alive()) {
        host.saving.set(false);
      }
    }
  }

  return {
    startEdit,
    cancelEdit,
    saveEdit,
    askDelete,
    cancelDelete,
    confirmDelete,
    openAdd,
    closeAdd,
    patchAdd,
    submitAdd,
  };
}
