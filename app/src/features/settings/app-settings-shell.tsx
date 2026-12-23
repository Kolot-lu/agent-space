import { View } from "nsh";
import type { DaemonClient } from "../../api";
import type { Project } from "../../generated";
import type { CommandsStore } from "../commands";
import {
  AppSettingsNav,
  type AppSettingsSection,
} from "./app-settings-nav";
import {
  DataSettings,
  type DataSettingsController,
} from "./data";
import { DevicesSettings, type DevicesSettingsProps } from "./devices";
import { NotificationsSettings, type NotifySettingsHost } from "./notifications";
import { PreviewSettings } from "./preview";
import { TemplatesSettings } from "./templates";
import { ModelsSettingsScreen } from "./models-settings-screen";
import { ResourcesSettings } from "./resources-settings";
import { StatsSettings } from "../stats";
import type { UpdateHub, UpdatesController } from "../updates";
import { UsageSettings } from "../usage";

export type AppSettingsShellProps = {
  readonly client: DaemonClient;
  readonly commands: CommandsStore;
  readonly section: AppSettingsSection;
  readonly onSectionChange: (section: AppSettingsSection) => void;
  readonly onSetupProvider?: () => void;
  readonly isReady?: (provider: string) => boolean;
  /** Re-runs ensure-daemon + connect after a Data restore. */
  readonly reconnectDaemon?: () => void | Promise<void>;
  /** Injected for tests / screenshots. */
  readonly dataController?: DataSettingsController;
  readonly projects?: readonly Project[] | null;
  /** Injected clock for usage meters in tests / screenshots. */
  readonly nowMs?: number;
  readonly currentProject?: Project | null;
  readonly onOpenProjectStorage?: (project: Project) => void;
  readonly onOpenProjectMemory?: (project: Project) => void;
  /** Injected sidecar and access for tests / screenshots. */
  readonly devices?: Pick<DevicesSettingsProps, "sidecar" | "access" | "extra">;
  /** Notification switches: per-device OS state of this laptop and per-daemon events. */
  readonly notifications?: NotifySettingsHost;
  /** Update status of this device (Data page) and of remote devices (Devices page). */
  readonly updates?: { readonly controller: UpdatesController; readonly hub: UpdateHub };
  /** Client of a remote device, for its update row. */
  readonly clientOfDevice?: DevicesSettingsProps["clientOfDevice"];
};

/**
 * App Settings: left nav (Models · Model stats · Usage & limits · Resources · Data · Devices · Preview) and the active page.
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
        <If when={props.section === "stats"}>
          <StatsSettings
            client={props.client}
            projects={props.projects}
          />
        </If>
        <If when={props.section === "usage"}>
          <UsageSettings
            client={props.client}
            projects={props.projects}
            nowMs={props.nowMs}
          />
        </If>
        <If when={props.section === "resources"}>
          <ResourcesSettings
            store={props.commands}
            client={props.client}
            projects={props.projects}
            onOpenProjectStorage={props.onOpenProjectStorage}
          />
        </If>
        <If when={props.section === "data"}>
          <DataSettings
            client={props.client}
            reconnectDaemon={
              props.reconnectDaemon ?? (() => undefined)
            }
            controller={props.dataController}
            currentProject={props.currentProject ?? null}
            onOpenProjectMemory={props.onOpenProjectMemory}
            updates={props.updates?.controller}
          />
        </If>
        <If when={props.section === "notifications" && props.notifications != null}>
          <NotificationsSettings host={props.notifications!} />
        </If>
        <If when={props.section === "templates"}>
          <TemplatesSettings
            client={props.client}
            projects={props.projects}
            currentProject={props.currentProject}
          />
        </If>
        <If when={props.section === "preview"}>
          <PreviewSettings client={props.client} />
        </If>
        <If when={props.section === "devices"}>
          <DevicesSettings
            client={props.client}
            nowMs={props.nowMs}
            sidecar={props.devices?.sidecar}
            access={props.devices?.access}
            extra={props.devices?.extra}
            updateHub={props.updates?.hub}
            clientOfDevice={props.clientOfDevice}
          />
        </If>
      </View>
    </View>
  );
}
