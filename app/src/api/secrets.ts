import type {
  EnvFindingDto,
  EnvImportItemDto,
  ProjectId,
  RepoId,
  SecretDto,
  SecretId,
  SecretScopeDto,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Secret metadata for a project (`list_secrets`). Optional repo and env filters.
 */
export async function listSecrets(
  client: DaemonClient,
  project: ProjectId,
  repo?: RepoId,
  env?: string,
): Promise<SecretDto[]> {
  const outcome = await client.request({
    type: "list_secrets",
    project,
    ...(repo != null ? { repo } : {}),
    ...(env != null ? { env } : {}),
  });
  return expectOutput(outcome, "secrets", "list_secrets").secrets;
}

/**
 * Creates a secret. The value travels UI → daemon only (`create_secret`).
 */
export async function createSecret(
  client: DaemonClient,
  params: {
    project: ProjectId;
    name: string;
    description: string;
    scope: SecretScopeDto;
    env: string;
    value: string;
  },
): Promise<SecretDto> {
  const outcome = await client.request({
    type: "create_secret",
    ...params,
  });
  return expectOutput(outcome, "secret", "create_secret").secret;
}

/**
 * Updates description and/or vault value (`update_secret`).
 */
export async function updateSecret(
  client: DaemonClient,
  secret: SecretId,
  description?: string,
  value?: string,
): Promise<SecretDto> {
  const outcome = await client.request({
    type: "update_secret",
    secret,
    ...(description != null ? { description } : {}),
    ...(value != null ? { value } : {}),
  });
  return expectOutput(outcome, "secret", "update_secret").secret;
}

/**
 * Deletes metadata and the vault value (`delete_secret`).
 */
export async function deleteSecret(
  client: DaemonClient,
  secret: SecretId,
): Promise<void> {
  const outcome = await client.request({
    type: "delete_secret",
    secret,
  });
  expectOutput(outcome, "done", "delete_secret");
}

/**
 * Scans project repos for `.env*` files. Findings carry key names only (`scan_env_files`).
 */
export async function scanEnvFiles(
  client: DaemonClient,
  project: ProjectId,
): Promise<EnvFindingDto[]> {
  const outcome = await client.request({
    type: "scan_env_files",
    project,
  });
  return expectOutput(outcome, "env_findings", "scan_env_files").findings;
}

/**
 * Imports selected keys from a re-read `.env*` file (`import_env`).
 */
export async function importEnv(
  client: DaemonClient,
  params: {
    project: ProjectId;
    repo: RepoId;
    relative: string;
    env: string;
    items: EnvImportItemDto[];
    overwrite: boolean;
    delete_source: boolean;
  },
): Promise<{ imported: string[]; skippedExisting: string[]; deletedSource: boolean }> {
  const outcome = await client.request({
    type: "import_env",
    ...params,
  });
  const output = expectOutput(outcome, "env_imported", "import_env");
  return {
    imported: output.imported,
    skippedExisting: output.skipped_existing,
    deletedSource: output.deleted_source,
  };
}
