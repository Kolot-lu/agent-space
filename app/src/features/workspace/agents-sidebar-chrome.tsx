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
  readonly onSelectProjects?: () => void;
  readonly onSelectCommands?: () => void;
  readonly onSelectSettings?: () => void;
  readonly onSelectProviders?: () => void;
};

/**
 * Bottom of the workspace sidebar: Projects, Commands, Settings, Providers.
 * Devices slots in later between Projects and Commands.
 */
export function SidebarFooter(props: SidebarFooterProps) {
  const hasLinks =
    props.onSelectProjects != null ||
    props.onSelectCommands != null ||
    props.onSelectSettings != null ||
    props.onSelectProviders != null;
  return (
    <If when={hasLinks}>
      <View
        testID="workspace-sidebar-footer"
        class="flex-none px-1.5 pb-2 pt-1 border-t border-sidebar-border gap-0.5"
      >
        <If when={props.onSelectProjects != null}>
          <Button
            icon="list"
            label="Projects"
            size="sm"
            variant="ghost"
            testID="workspace-nav-projects"
            accessibilityLabel="Projects"
            class="w-full justify-start"
            onPress={props.onSelectProjects}
          />
        </If>
        <If when={props.onSelectCommands != null}>
          <Button
            icon="terminal"
            label="Commands"
            size="sm"
            variant="ghost"
            testID="workspace-nav-commands"
            accessibilityLabel="Commands"
            class="w-full justify-start"
            onPress={props.onSelectCommands}
          />
        </If>
        <If when={props.onSelectSettings != null}>
          <Button
            icon="sliders"
            label="Settings"
            size="sm"
            variant="ghost"
            testID="workspace-nav-app-settings"
            accessibilityLabel="Settings"
            class="w-full justify-start"
            onPress={props.onSelectSettings}
          />
        </If>
        <If when={props.onSelectProviders != null}>
          <Button
            icon="doctor"
            label="Providers"
            size="sm"
            variant="ghost"
            testID="workspace-nav-providers"
            accessibilityLabel="Providers"
            class="w-full justify-start"
            onPress={props.onSelectProviders}
          />
        </If>
      </View>
    </If>
  );
}
