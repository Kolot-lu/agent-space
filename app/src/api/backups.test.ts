import { expect, test } from "nsh/test";
import {
  createBackup,
  listBackups,
  restoreBackup,
  setBackupKeepDaily,
} from "./backups";
import { exchange, openedClient } from "./fake-client";

const SAMPLE_BACKUP = {
  name: "kas-20261218-090000-manual-v9.db",
  reason: "manual" as const,
  created_at: 1_734_508_800,
  size_bytes: 48_000_000,
  schema_version: 9,
  compatible: true,
};

const SAMPLE_LIST = {
  items: [SAMPLE_BACKUP],
  data_dir: "/Users/me/Library/Application Support/lu.kolot.kas",
  db_size_bytes: 48_000_000,
  keep_daily: 7,
};

test("listBackups / createBackup / restoreBackup / setBackupKeepDaily", async () => {
  const { client, socket } = await openedClient();

  const listPending = listBackups(client);
  expect(
    await exchange(socket, listPending, {
      status: "success",
      output: { type: "backup_list", list: SAMPLE_LIST },
    }),
  ).toEqual({ type: "list_backups" });
  await expect(listPending).resolves.toEqual(SAMPLE_LIST);

  const createPending = createBackup(client);
  expect(
    await exchange(socket, createPending, {
      status: "success",
      output: { type: "backup_info", backup: SAMPLE_BACKUP },
    }),
  ).toEqual({ type: "create_backup" });
  await expect(createPending).resolves.toEqual(SAMPLE_BACKUP);

  const restorePending = restoreBackup(client, SAMPLE_BACKUP.name);
  expect(
    await exchange(socket, restorePending, {
      status: "success",
      output: {
        type: "restore_outcome",
        outcome: { restart_required: true },
      },
    }),
  ).toEqual({ type: "restore_backup", name: SAMPLE_BACKUP.name });
  await expect(restorePending).resolves.toEqual({ restart_required: true });

  const keepPending = setBackupKeepDaily(client, 14);
  expect(
    await exchange(socket, keepPending, {
      status: "success",
      output: { type: "backup_keep_daily", keep: 14 },
    }),
  ).toEqual({ type: "set_backup_keep_daily", keep: 14 });
  await expect(keepPending).resolves.toBe(14);

  client.dispose();
});
