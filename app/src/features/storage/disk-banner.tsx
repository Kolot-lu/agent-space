import { Text, View } from "nsh";
import { Banner, Button } from "../../ui";
import { bannerBody, bannerLead, bannerText } from "./disk-banner-text";

export type DiskBannerLevel = "ok" | "warn" | "pause";

export type DiskBannerModel = {
  readonly level: DiskBannerLevel;
  readonly freePercent: number;
  readonly freeBytes: number;
  readonly neededBytes: number;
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
