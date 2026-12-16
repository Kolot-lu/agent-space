import { Text, View } from "nsh";
import { Button, PRODUCT_NAME } from "../../ui";
import type { OutdatedDaemonController } from "./controller";

export type OutdatedDaemonBannerProps = {
  readonly controller: OutdatedDaemonController;
};

/**
 * Full-width warning strip under the title bar while the daemon is outdated.
 */
export function OutdatedDaemonBanner(props: OutdatedDaemonBannerProps) {
  const controller = props.controller;
  const restarting = () => controller.isRestarting();
  const error = () => controller.errorMessage();

  return (
    <If when={controller.showsBanner()}>
      <View
        testID="outdated-daemon-banner"
        accessibilityLabel={`${PRODUCT_NAME} was updated. Agents are still running on the previous version.`}
        class="px-4 py-2 border-b border-s-wait bg-s-wait-bg flex-row items-center gap-3 flex-wrap"
      >
        <View class="flex-1 min-w-[220px] gap-0.5">
          <Text
            testID="outdated-daemon-banner-title"
            class="text-[13px] leading-[18px] text-foreground"
          >
            {`${PRODUCT_NAME} was updated. Agents are still running on the previous version.`}
          </Text>
          <Text
            testID="outdated-daemon-banner-hint"
            class="text-[12px] leading-[16px] text-muted-foreground"
          >
            It restarts by itself when no agent is working.
          </Text>
          <If when={error() != null && error() !== ""}>
            <Text
              testID="outdated-daemon-banner-error"
              class="text-[12px] leading-[16px] text-destructive"
            >
              {error()}
            </Text>
          </If>
        </View>
        <Button
          label="Restart now"
          size="sm"
          testID="outdated-daemon-restart-now"
          disabled={restarting()}
          busy={restarting()}
          onPress={controller.openConfirm}
        />
      </View>
    </If>
  );
}
