import {
  createSecret,
  deleteSecret,
  errorMessage,
  importEnv,
  restartCommands,
  rotateSecret,
  scanEnvFiles,
  updateSecret,
  type DaemonClient,
} from "../../api";
import type { EnvFindingDto, ProjectId, SecretScopeDto } from "../../generated";

export type SecretImportInput = {
  readonly repo: string;
  readonly relative: string;
  readonly env: string;
  readonly items: { name: string; description: string }[];
  readonly overwrite: boolean;
  readonly deleteSource: boolean;
};

export type SecretSaveInput = {
  readonly name: string;
  readonly description: string;
  readonly scope: SecretScopeDto;
  readonly env: string;
  readonly value: string;
};

type MutateSink = {
  readonly editor: () => "add" | "edit" | "rotate" | "delete" | null;
  readonly editingId: () => string | null;
  readonly affected: () => { secret: string; runs: string[] } | null;
  readonly setFindings: (rows: EnvFindingDto[]) => void;
  readonly setImportOpen: (open: boolean) => void;
  readonly setEditor: (mode: "add" | "edit" | "rotate" | "delete" | null) => void;
  readonly setAffected: (
    next: { secret: string; runs: string[] } | null,
  ) => void;
  readonly setError: (text: string | null) => void;
  readonly reload: () => Promise<void>;
};

/** Import, save, rotate, delete and restart actions for the Secrets screen. */
export function createSecretMutations(
  client: DaemonClient,
  project: ProjectId,
  sink: MutateSink,
) {
  return {
    openImport: async () => {
      sink.setError(null);
      try {
        sink.setFindings(await scanEnvFiles(client, project));
        sink.setImportOpen(true);
      } catch (caught) {
        sink.setError(errorMessage(caught));
      }
    },
    runImport: async (input: SecretImportInput) => {
      try {
        await importEnv(client, {
          project,
          repo: input.repo,
          relative: input.relative,
          env: input.env,
          items: input.items,
          overwrite: input.overwrite,
          delete_source: input.deleteSource,
        });
        sink.setImportOpen(false);
        await sink.reload();
      } catch (caught) {
        sink.setError(errorMessage(caught));
      }
    },
    saveSecret: async (input: SecretSaveInput) => {
      try {
        const id = sink.editingId();
        if (sink.editor() === "edit" && id != null) {
          await updateSecret(
            client,
            id,
            input.description,
            input.value === "" ? undefined : input.value,
          );
        } else {
          await createSecret(client, { project, ...input });
        }
        sink.setEditor(null);
        await sink.reload();
      } catch (caught) {
        sink.setError(errorMessage(caught));
      }
    },
    rotate: async (id: string, value: string) => {
      try {
        const result = await rotateSecret(client, id, value);
        sink.setEditor(null);
        if (result.affectedRuns.length > 0) {
          sink.setAffected({ secret: id, runs: result.affectedRuns });
        }
        await sink.reload();
      } catch (caught) {
        sink.setError(errorMessage(caught));
      }
    },
    confirmDelete: async () => {
      const id = sink.editingId();
      if (id == null) {
        return;
      }
      try {
        await deleteSecret(client, id);
        sink.setEditor(null);
        await sink.reload();
      } catch (caught) {
        sink.setError(errorMessage(caught));
      }
    },
    restartAffected: async () => {
      const pending = sink.affected();
      if (pending == null) {
        return;
      }
      try {
        await restartCommands(client, project, pending.runs, pending.secret);
        sink.setAffected(null);
      } catch (caught) {
        sink.setError(errorMessage(caught));
      }
    },
  };
}
