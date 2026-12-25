import { Text, View, type JSX } from "nsh";
import { Button as NshButton } from "nsh/base";
import { Mark, PRODUCT_NAME, SideItem } from "../../ui";

/**
 * 232 px sidebar column shared by every page of the app shell.
 */
export function SidebarFrame(props: {
  readonly testID?: string;
  readonly children?: JSX.Element;
}) {
  return (
    <View
      testID={props.testID}
      class="w-[232px] flex-none self-stretch flex flex-col bg-sidebar border-r border-sidebar-border px-2 pt-2.5 pb-2.5"
    >
      {props.children}
    </View>
  );
}

/**
 * Product mark + wordmark at the top of the sidebar; opens Projects when pressable.
 */
export function SidebarBrand(props: { readonly onPress?: () => void }) {
  return (
    <NshButton
      testID="workspace-brand"
      accessibilityLabel={PRODUCT_NAME}
      disabled={props.onPress == null}
      onPress={props.onPress}
      class="flex-row items-center gap-2 px-2 pt-1 pb-3 flex-none min-w-0 rounded-(--radius)"
    >
      <Mark size={22} testID="workspace-mark" />
      <Text
        testID="workspace-wordmark"
        class="flex-1 min-w-0 text-[14px] leading-[18px] font-semibold text-sidebar-foreground truncate"
      >
        {PRODUCT_NAME}
      </Text>
    </NshButton>
  );
}

/** Uppercase 11 px section caption (design `t-cap`). */
export function SidebarCaption(props: { readonly label: string; readonly testID?: string }) {
  return (
    <Text
      testID={props.testID}
      class="px-2 pt-0.5 pb-1 text-[11px] leading-[14px] font-semibold uppercase tracking-wider text-fg-3 truncate"
    >
      {props.label}
    </Text>
  );
}

/** Thin divider between sidebar sections. */
export function SidebarRule(props: { readonly class?: string }) {
  return <View class={`h-px bg-sidebar-border mx-1 flex-none ${props.class ?? ""}`} />;
}

/** App-level footer destinations (design Sidebar bottom). */
export type SidebarFooterItem = "devices" | "commands" | "settings" | "providers";

export type SidebarFooterProps = {
  readonly active?: SidebarFooterItem | null;
  readonly devicesHint?: string | null;
  readonly commandsHint?: string | null;
  readonly providersHint?: string | null;
  readonly onSelectDevices?: () => void;
  readonly onSelectCommands?: () => void;
  readonly onSelectSettings?: () => void;
  readonly onSelectProviders?: () => void;
};

/**
 * Bottom of the sidebar: Devices, Commands, Settings, Providers.
 */
export function SidebarFooter(props: SidebarFooterProps) {
  const hasLinks =
    props.onSelectDevices != null ||
    props.onSelectCommands != null ||
    props.onSelectSettings != null ||
    props.onSelectProviders != null;
  const on = (item: SidebarFooterItem): boolean => props.active === item;
  return (
    <If when={hasLinks}>
      <View testID="workspace-sidebar-footer" class="flex-none pt-1.5 gap-0.5">
        <SidebarRule class="mb-1.5" />
        <If when={props.onSelectDevices != null}>
          <SideItem
            icon="server"
            label="Devices"
            count={props.devicesHint ?? null}
            countTone="hint"
            selected={on("devices")}
            testID="workspace-nav-devices"
            onPress={props.onSelectDevices}
          />
        </If>
        <If when={props.onSelectCommands != null}>
          <SideItem
            icon="terminal"
            label="Commands"
            count={props.commandsHint ?? null}
            countTone="hint"
            selected={on("commands")}
            testID="workspace-nav-commands"
            onPress={props.onSelectCommands}
          />
        </If>
        <If when={props.onSelectSettings != null}>
          <SideItem
            icon="sliders"
            label="Settings"
            selected={on("settings")}
            testID="workspace-nav-app-settings"
            onPress={props.onSelectSettings}
          />
        </If>
        <If when={props.onSelectProviders != null}>
          <SideItem
            icon="plug"
            label="Providers"
            count={props.providersHint ?? null}
            countTone="hint"
            selected={on("providers")}
            testID="workspace-nav-providers"
            onPress={props.onSelectProviders}
          />
        </If>
      </View>
    </If>
  );
}
