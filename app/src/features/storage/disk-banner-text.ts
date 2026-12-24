import type { DiskBannerModel } from "./disk-banner";
import { formatStorageSize } from "./format";

export function bannerLead(disk: DiskBannerModel): string {
  const free = formatStorageSize(disk.freeBytes);
  if (disk.level === "pause") {
    return `Disk full: ${free} free.`;
  }
  return `Disk almost full: ${free} free.`;
}

export function bannerBody(disk: DiskBannerModel): string {
  if (disk.level === "pause") {
    const needed = formatStorageSize(disk.neededBytes);
    const extra =
      disk.autoCleanedBytes != null
        ? ` Safe space was cleaned automatically (${formatStorageSize(disk.autoCleanedBytes)}).`
        : "";
    return `New agent workspaces are paused until ${needed} is free.${extra}`;
  }
  return "Free space in Storage.";
}

export function bannerText(disk: DiskBannerModel): string {
  return `${bannerLead(disk)} ${bannerBody(disk)}`;
}
