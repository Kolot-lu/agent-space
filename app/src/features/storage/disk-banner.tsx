import { Text, View } from "nsh";
import { Banner, Button } from "../../ui";
import { formatStorageSize } from "./format";

export type DiskBannerLevel = "ok" | "warn" | "pause";

export type DiskBannerModel = {
  readonly level: DiskBannerLevel;
  readonly freePercent: number;
  readonly freeBytes: number;
  readonly autoCleanedBytes?: number;
  readonly projectId: string;
};

export type DiskStorageBannerProps = {
  readonly disk: DiskBannerModel | null;
  readonly onOpenStorage: () => void;
};

/**
 * App-wide disk warn / pause strip from `StorageReport.disk`.
 */
export function DiskStorageBanner(props: DiskStorageBannerProps) {
  const disk = () => props.disk;
  const show = () => disk() != null && disk()!.level !== "ok";
  return (
    <If when={show()}>
      <Banner
        tone={disk()!.level === "pause" ? "fail" : "warn"}
        icon={disk()!.level === "pause" ? "pause" : "warn"}
        testID="storage-disk-banner"
        accessibilityLabel={bannerText(disk()!)}
        actions={
          <Button
            label="Open Storage"
            size="sm"
            testID="storage-disk-open"
            onPress={props.onOpenStorage}
          />
        }
      >
        <View class="flex-row flex-wrap items-baseline gap-x-1">
          <Text class="text-[13px] leading-[18px] font-semibold text-foreground">
            {bannerLead(disk()!)}
          </Text>
          <Text class="text-[13px] leading-[18px] text-foreground">
            {bannerBody(disk()!)}
          </Text>
        </View>
      </Banner>
    </If>
  );
}

function bannerLead(disk: DiskBannerModel): string {
  if (disk.level === "pause") {
    return "Disk full:";
  }
  return `Disk almost full: ${disk.freePercent} % free (${formatStorageSize(disk.freeBytes)}).`;
}

function bannerBody(disk: DiskBannerModel): string {
  if (disk.level === "pause") {
    const extra =
      disk.autoCleanedBytes != null
        ? ` Safe space was cleaned automatically (${formatStorageSize(disk.autoCleanedBytes)}).`
        : "";
    return `new agent workspaces are paused until 15 % / 20 GB free.${extra}`;
  }
  return "Free space in Storage.";
}

function bannerText(disk: DiskBannerModel): string {
  return `${bannerLead(disk)} ${bannerBody(disk)}`;
}
