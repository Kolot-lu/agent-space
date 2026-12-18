import type {
  BackupInfo,
  BackupList,
  RestoreOutcome,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Lists backups and data-folder stats (`list_backups`).
 */
export async function listBackups(client: DaemonClient): Promise<BackupList> {
  const outcome = await client.request({ type: "list_backups" });
  return expectOutput(outcome, "backup_list", "list_backups").list;
}

/**
 * Creates a manual backup (`create_backup`).
 */
export async function createBackup(client: DaemonClient): Promise<BackupInfo> {
  const outcome = await client.request({ type: "create_backup" });
  return expectOutput(outcome, "backup_info", "create_backup").backup;
}

/**
 * Stages a restore and signals a daemon restart (`restore_backup`).
 */
export async function restoreBackup(
  client: DaemonClient,
  name: string,
): Promise<RestoreOutcome> {
  const outcome = await client.request({ type: "restore_backup", name });
  return expectOutput(outcome, "restore_outcome", "restore_backup").outcome;
}

/**
 * Sets how many daily backups to keep (`set_backup_keep_daily`).
 */
export async function setBackupKeepDaily(
  client: DaemonClient,
  keep: number,
): Promise<number> {
  const outcome = await client.request({
    type: "set_backup_keep_daily",
    keep,
  });
  return expectOutput(outcome, "backup_keep_daily", "set_backup_keep_daily")
    .keep;
}
