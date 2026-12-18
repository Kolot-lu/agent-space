import os from "os";
import type { BackupList } from "../src/generated";

/** Neutral sample listing for Settings › Data tests and screenshots. */
export function sampleBackupList(
  overrides: Partial<BackupList> = {},
): BackupList {
  const today = Math.floor(Date.parse("2026-12-18T09:00:00") / 1000);
  const dataDir = `${os.homedir()}/Library/Application Support/lu.kolot.kas`;
  return {
    items: [
      {
        name: "kas-20261218-090000-daily-v9.db",
        reason: "daily",
        created_at: today,
        size_bytes: 48 * 1024 * 1024,
        schema_version: 9,
        compatible: true,
      },
      {
        name: "kas-20261218-081200-manual-v9.db",
        reason: "manual",
        created_at: Math.floor(Date.parse("2026-12-18T08:12:00") / 1000),
        size_bytes: 48 * 1024 * 1024,
        schema_version: 9,
        compatible: true,
      },
      {
        name: "kas-20261217-090000-daily-v9.db",
        reason: "daily",
        created_at: Math.floor(Date.parse("2026-12-17T09:00:00") / 1000),
        size_bytes: 47 * 1024 * 1024,
        schema_version: 9,
        compatible: true,
      },
      {
        name: "kas-20261214-103000-before-migration-v10.db",
        reason: "before_migration",
        created_at: Math.floor(Date.parse("2026-12-14T10:30:00") / 1000),
        size_bytes: 47 * 1024 * 1024,
        schema_version: 10,
        compatible: false,
      },
      {
        name: "kas-20261210-182200-before-update-v9.db",
        reason: "before_update",
        created_at: Math.floor(Date.parse("2026-12-10T18:22:00") / 1000),
        size_bytes: 47 * 1024 * 1024,
        schema_version: 9,
        compatible: true,
      },
    ],
    data_dir: dataDir,
    db_size_bytes: 48 * 1024 * 1024,
    keep_daily: 7,
    ...overrides,
  };
}
