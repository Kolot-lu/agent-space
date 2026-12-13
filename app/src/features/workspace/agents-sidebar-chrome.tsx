import { Text, View } from "nsh";
import { Button, Mark, PRODUCT_NAME } from "../../ui";

/**
 * Product mark + wordmark at the top of the workspace sidebar.
 */
export function SidebarBrand() {
  return (
    <View
      testID="workspace-brand"
      accessibilityLabel={PRODUCT_NAME}
      class="flex-row items-center gap-2 px-2.5 pt-2 pb-1 flex-none min-w-0"
    >
      <Mark size={22} testID="workspace-mark" />
      <Text
        testID="workspace-wordmark"
        class="flex-1 min-w-0 text-[14px] leading-[18px] font-semibold text-sidebar-foreground truncate"
      >
        {PRODUCT_NAME}
      </Text>
    </View>
  );
}

export type SidebarFooterProps = {
  readonly onSelectDoctor?: () => void;
};

/**
 * Bottom of the workspace sidebar: Doctor, matching the design.
 */
export function SidebarFooter(props: SidebarFooterProps) {
  return (
    <If when={props.onSelectDoctor != null}>
      <View class="flex-none px-1.5 pb-2 pt-1 border-t border-sidebar-border">
        <Button
          icon="doctor"
          label="Doctor"
          size="sm"
          variant="ghost"
          testID="workspace-nav-doctor"
          accessibilityLabel="Doctor"
          class="w-full justify-start"
          onPress={props.onSelectDoctor}
        />
      </View>
    </If>
  );
}
