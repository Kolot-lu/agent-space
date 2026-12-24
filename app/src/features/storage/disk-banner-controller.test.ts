import { expect, test } from "nsh/test";
import { bannerFromReports } from "./disk-banner-controller";
import { bannerText } from "./disk-banner-text";
import { sampleStorageReport } from "./sample";

const GB = 1024 * 1024 * 1024;

test("bannerFromReports picks the worst disk level and dedicated cleanup", () => {
  expect(bannerFromReports([sampleStorageReport()])).toBe(null);

  const warn = bannerFromReports([
    sampleStorageReport({
      disk: { level: "warn", free_percent: 8, needed_bytes: 20 * GB },
      volume_free_bytes: 36 * GB,
    }),
  ]);
  expect(warn?.level).toBe("warn");
  expect(warn?.freePercent).toBe(8);
  expect(warn?.projectId).toBe(sampleStorageReport().project_id);

  const pause = bannerFromReports([
    sampleStorageReport({ disk: { level: "warn", free_percent: 8, needed_bytes: 20 * GB } }),
    sampleStorageReport({
      disk: { level: "pause", free_percent: 3, needed_bytes: 20 * GB },
      volume_free_bytes: 14 * GB,
      last_auto_cleanup: { at: 1, freed_bytes: 4.3 * GB },
    }),
  ]);
  expect(pause?.level).toBe("pause");
  expect(pause?.autoCleanedBytes).toBe(4.3 * GB);

  const firstId = sampleStorageReport().project_id;
  const tied = bannerFromReports([
    sampleStorageReport({
      project_id: firstId,
      disk: { level: "warn", free_percent: 8, needed_bytes: 20 * GB },
    }),
    sampleStorageReport({
      project_id: "22222222-2222-4222-8222-222222222222",
      disk: { level: "warn", free_percent: 7, needed_bytes: 20 * GB },
    }),
  ]);
  expect(tied?.projectId).toBe(firstId);
});

test("banner text states the real free space and the space needed", () => {
  const pause = bannerFromReports([
    sampleStorageReport({
      disk: { level: "pause", free_percent: 4, needed_bytes: 20 * GB },
      volume_free_bytes: 18 * GB,
    }),
  ]);
  expect(pause).not.toBe(null);
  expect(bannerText(pause!)).toBe(
    "Disk full: 18 GB free. New agent workspaces are paused until 20 GB is free.",
  );
  const warn = bannerFromReports([
    sampleStorageReport({
      disk: { level: "warn", free_percent: 6, needed_bytes: 25 * GB },
      volume_free_bytes: 18 * GB,
    }),
  ]);
  expect(bannerText(warn!)).toBe("Disk almost full: 18 GB free. Free space in Storage.");
});
