import { View } from "nsh";
import type { DaemonClient } from "../../api";
import type { CommandsStore } from "../commands";
import {
  AppSettingsNav,
  type AppSettingsSection,
} from "./app-settings-nav";
import { ModelsSettingsScreen } from "./models-settings-screen";
import { ResourcesSettings } from "./resources-settings";

export type AppSettingsShellProps = {
  readonly client: DaemonClient;
  readonly commands: CommandsStore;
  readonly section: AppSettingsSection;
  readonly onSectionChange: (section: AppSettingsSection) => void;
  readonly onSetupProvider?: () => void;
  readonly isReady?: (provider: string) => boolean;
};

/**
 * App Settings: left nav (Models · Resources) and the active page.
 */
export function AppSettingsShell(props: AppSettingsShellProps) {
  return (
    <View testID="app-settings-shell" class="flex-1 flex-row min-w-0 bg-background">
      <AppSettingsNav
        section={props.section}
        onSelect={props.onSectionChange}
      />
      <View class="flex-1 min-w-0">
        <If when={props.section === "models"}>
          <ModelsSettingsScreen
            client={props.client}
            isReady={props.isReady}
            onSetupProvider={props.onSetupProvider}
          />
        </If>
        <If when={props.section === "resources"}>
          <ResourcesSettings store={props.commands} />
        </If>
      </View>
    </View>
  );
}
