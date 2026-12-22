import type {
  AgentId,
  CommandId,
  CommandRun,
  EnvFindingDto,
  EnvImportItemDto,
  ProjectId,
  RepoId,
  RoleFilterDto,
  SecretDto,
  SecretId,
  SecretScopeDto,
  SecretUseDto,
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

/**
 * Newest secret-use rows (`list_secret_uses`). Optional secret and agent filters.
 */
export async function listSecretUses(
  client: DaemonClient,
  project: ProjectId,
  limit: number,
  secret?: SecretId,
  agent?: AgentId,
): Promise<SecretUseDto[]> {
  const outcome = await client.request({
    type: "list_secret_uses",
    project,
    limit,
    ...(secret != null ? { secret } : {}),
    ...(agent != null ? { agent } : {}),
  });
  return expectOutput(outcome, "secret_uses", "list_secret_uses").uses;
}

/**
 * Replaces who may use a secret (`set_secret_roles`).
 */
export async function setSecretRoles(
  client: DaemonClient,
  secret: SecretId,
  roles: RoleFilterDto,
): Promise<SecretDto> {
  const outcome = await client.request({
    type: "set_secret_roles",
    secret,
    roles,
  });
  return expectOutput(outcome, "secret", "set_secret_roles").secret;
}

/**
 * Returns a secret value after OS user-presence (`reveal_secret`).
 */
export async function revealSecret(
  client: DaemonClient,
  secret: SecretId,
): Promise<string> {
  const outcome = await client.request({
    type: "reveal_secret",
    secret,
  });
  return expectOutput(outcome, "secret_value", "reveal_secret").value;
}

/**
 * Replaces the vault value and lists running commands that resolved it (`rotate_secret`).
 */
export async function rotateSecret(
  client: DaemonClient,
  secret: SecretId,
  value: string,
): Promise<{ secret: SecretDto; affectedRuns: CommandId[] }> {
  const outcome = await client.request({
    type: "rotate_secret",
    secret,
    value,
  });
  const output = expectOutput(outcome, "secret_rotated", "rotate_secret");
  return { secret: output.secret, affectedRuns: output.affected_runs };
}

/**
 * One-shot grant for `(agent, secret)` until the next successful resolve (`allow_secret_once`).
 */
export async function allowSecretOnce(
  client: DaemonClient,
  project: ProjectId,
  agent: AgentId,
  secret: SecretId,
): Promise<void> {
  const outcome = await client.request({
    type: "allow_secret_once",
    project,
    agent,
    secret,
  });
  expectOutput(outcome, "done", "allow_secret_once");
}

/**
 * Records a denied grant on the audit log (`deny_secret_grant`).
 */
export async function denySecretGrant(
  client: DaemonClient,
  project: ProjectId,
  secret: SecretId,
  agent?: AgentId,
): Promise<void> {
  const outcome = await client.request({
    type: "deny_secret_grant",
    project,
    secret,
    ...(agent != null ? { agent } : {}),
  });
  expectOutput(outcome, "done", "deny_secret_grant");
}

/**
 * Kills and re-runs commands that resolved a rotated secret (`restart_commands`).
 */
export async function restartCommands(
  client: DaemonClient,
  project: ProjectId,
  runs: CommandId[],
  secret: SecretId,
): Promise<CommandRun[]> {
  const outcome = await client.request({
    type: "restart_commands",
    project,
    runs,
    secret,
  });
  return expectOutput(outcome, "restarted_commands", "restart_commands")
    .commands;
}
