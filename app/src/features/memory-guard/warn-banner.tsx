import { Text, View } from "nsh";
import { Banner, Button, IconButton } from "../../ui";
import { bannerBodyText, bannerLeadText } from "./format";
import type { MemoryGuardController } from "./controller";

export type MemoryWarnBannerProps = {
  readonly controller: MemoryGuardController;
};

/**
 * Shell-level memory warn strip (design Agents memory85).
 */
export function MemoryWarnBanner(props: MemoryWarnBannerProps) {
  const controller = props.controller;
  const view = () => controller.view();
  return (
    <If when={controller.showBanner()}>
      <Banner
        tone="warn"
        icon="warn"
        testID="memory-warn-banner"
        accessibilityLabel={bannerLeadText(view().ram)}
        actions={
          <View class="flex-row items-center gap-1.5">
            <Button
              label="Show heaviest commands"
              size="sm"
              testID="memory-warn-show-heaviest"
              onPress={controller.openAskFromBanner}
            />
            <Button
              label="Memory policy"
              size="sm"
              variant="ghost"
              testID="memory-warn-policy"
              onPress={controller.openResources}
            />
            <IconButton
              icon="x"
              size="sm"
              variant="ghost"
              testID="memory-warn-dismiss"
              accessibilityLabel="Dismiss memory warning"
              onPress={controller.dismissBanner}
            />
          </View>
        }
      >
        <View
          testID="memory-warn-text"
          class="flex-row flex-wrap items-baseline gap-x-1"
        >
          <Text class="text-[13px] leading-[18px] font-semibold text-foreground">
            {() => bannerLeadText(view().ram)}
          </Text>
          <Text class="text-[13px] leading-[18px] text-foreground">
            {() => bannerBodyText(view())}
          </Text>
        </View>
      </Banner>
    </If>
  );
}
