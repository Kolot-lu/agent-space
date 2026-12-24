import { Text, View, keymap, type JSX } from "nsh";
import { Button as NshButton, Tooltip } from "nsh/base";
import type { ConnStatus, DaemonClient, ProjectIconCache } from "../api";
import { AutonomySwitch } from "../features/autonomy";
import { PendingChangesBadge } from "../features/changesets";
import type { AccountUsageDto, LimitState, Project, ProviderInfo } from "../generated";
import {
  Button,
  Icon,
  Mark,
  PRODUCT_NAME,
  ResourceGauge,
  StatusDot,
  displayProjectPath,
  pressableClass,
} from "../ui";
import type { AppScreen } from "./app-session";
import { TopBarLimits } from "./top-bar-limits";
import { TopBarSwitcher } from "./top-bar-switcher";
import { TopBarUsage, type TopBarUsageProps } from "./top-bar-usage";
export type TopBarProps = {
  readonly screen: AppScreen;
  readonly status: ConnStatus;
  readonly detail: string;
  /** Product mark when no project is open. */
  readonly showBrand: boolean;
  readonly devMode: boolean;
  readonly showProjects: boolean;
  /** Open project (workspace / project context). */
  readonly project?: Project | null;
  readonly projects?: readonly Project[];
  readonly client?: DaemonClient | null;
  /** Device switcher shown first in the bar (only when remote devices exist). */
  readonly deviceSwitcher?: JSX.Element;
  /** Status of the local KAS service (running in background / stopped). */
  readonly serviceStatus?: JSX.Element;
  /** Device the open project lives on when it is not this one. */
  readonly remoteDevice?: string;
  readonly iconCache?: ProjectIconCache;
  /** Current git branch when the app already knows it. */
  readonly branch?: string | null;
  readonly ramPercent?: number | null;
  readonly cpuPercent?: number | null;
  readonly pendingPermissionCount?: number;
  /** Active provider limits (`list_limits`). */
  readonly limits?: readonly LimitState[];
  readonly limitsNowMs?: number;
  readonly onLimitChipPress?: (provider: string) => void;
  /** Latest account usage snapshots (`list_account_usage`). */
  readonly usage?: readonly AccountUsageDto[];
  readonly usageProviders?: readonly ProviderInfo[];
  readonly usageNowMs?: number;
  readonly todayTokens?: number | null;
  readonly keptOut?: TopBarUsageProps["keptOut"];
  readonly onUsageOpen?: () => void;
  /** Workspace-only ⌘K control. */
  readonly showQuickSwitcher?: boolean;
  readonly projectSwitcherOpen?: boolean;
  readonly onProjectSwitcherOpenChange?: (open: boolean) => void;
  readonly onProviders: () => void;
  readonly onSettings: () => void;
  readonly onCommands?: () => void;
  readonly onGallery: () => void;
  readonly onProjects: () => void;
  readonly onNewProject?: () => void;
  readonly onSelectProject?: (project: Project) => void;
  readonly onQuickSwitcher?: () => void;
  readonly onPermissions?: () => void;
  readonly onPanic: () => void;
};

/**
 * Flat 52 px top bar on every screen (design TopBar / layout rules).
 */
export function TopBar(props: TopBarProps) {
  const connected = (): boolean => props.status === "open";
  const showDev = (): boolean => props.devMode;
  const showNav = (): boolean => props.screen !== "workspace";
  const hasProject = (): boolean => props.project != null;
  function pendingCount(): number {
    return props.pendingPermissionCount ?? 0;
  }
  function hasLoad(): boolean {
    return props.ramPercent != null && props.cpuPercent != null;
  }

  return (
    <View
      testID="top-bar"
      class="min-h-[52px] w-full flex-row flex-wrap items-center gap-x-4 gap-y-2.5 px-3.5 py-2 bg-background border-b border-border"
    >
      <View class="flex-row items-center gap-2.5 flex-1 min-w-[280px]">
        {props.deviceSwitcher}
        <If when={hasProject()}>
          <TopBarSwitcher
            project={props.project!}
            projects={props.projects ?? []}
            client={props.client}
            iconCache={props.iconCache}
            open={props.projectSwitcherOpen}
            onOpenChange={props.onProjectSwitcherOpenChange}
            onSelectProject={(project) => props.onSelectProject?.(project)}
            onAllProjects={props.onProjects}
            onNewProject={() => {
              if (props.onNewProject != null) {
                props.onNewProject();
              } else {
                props.onProjects();
              }
            }}
          />
        </If>
        <If when={!hasProject() && props.showBrand}>
          <Mark size={16} testID="app-mark" />
          <Text class="text-[13px] font-semibold text-foreground" testID="app-title">
            {PRODUCT_NAME}
          </Text>
        </If>
        <If when={hasProject()}>
          <Text
            testID="top-bar-path"
            class="min-w-0 max-w-[280px] text-[12px] font-mono text-fg-3 truncate shrink"
            accessibilityLabel={props.project!.root}
            tooltip={
              <Tooltip
                placement="bottom"
                class="rounded-(--radius-sm) bg-popover px-2 py-1 border border-border shadow-sm max-w-[420px]"
              >
                <Text class="text-[12px] font-mono text-popover-foreground">
                  {props.project!.root}
                </Text>
              </Tooltip>
            }
          >
            {displayProjectPath(props.project!.root, props.remoteDevice)}
          </Text>
        </If>
        <If when={hasProject() && props.branch != null && props.branch !== ""}>
          <View
            testID="top-bar-branch"
            class="flex-row items-center gap-1 h-(--control-h-sm) px-2 rounded-(--radius-pill) border border-border bg-card flex-none"
          >
            <Icon name="branch" size={12} color="fg-2" decorative />
            <Text class="text-[12px] text-foreground">{props.branch}</Text>
          </View>
        </If>
        <If when={props.showQuickSwitcher === true}>
          <Button
            label={keymap.label("mod+k")}
            icon="search"
            size="sm"
            class="flex-none"
            testID="top-bar-quick-switcher"
            accessibilityLabel="Quick switcher"
            onPress={() => props.onQuickSwitcher?.()}
          />
        </If>
        <PendingChangesBadge
          client={props.client}
          projectId={props.project?.id}
        />
        <If when={showDev()}>
          <Text testID="conn-status" class="text-[12px] text-muted-foreground">
            status: {props.status}
          </Text>
          <Text testID="conn-detail" class="text-[12px] text-fg-3 flex-1 truncate">
            {props.detail}
          </Text>
        </If>
        <If when={!showDev() && !connected()}>
          <StatusDot
            toneClass="bg-s-fail"
            accessibilityLabel="Daemon not connected"
            testID="conn-indicator"
          />
          <Text testID="conn-offline" class="text-[12px] text-muted-foreground">
            Not connected
          </Text>
        </If>
        {props.serviceStatus}
      </View>

      <AutonomySwitch project={props.project} client={props.client} />
      <TopBarUsage
        usage={props.usage ?? []}
        providers={props.usageProviders ?? []}
        nowMs={props.usageNowMs}
        todayTokens={props.todayTokens}
        keptOut={props.keptOut}
        onOpen={props.onUsageOpen}
      />
      <TopBarLimits
        limits={props.limits ?? []}
        nowMs={props.limitsNowMs}
        onPressProvider={props.onLimitChipPress}
      />

      <If when={hasLoad()}>
        <View
          testID="top-bar-gauges"
          class="flex-row items-center gap-3.5 px-1"
          accessibilityLabel="Machine resources"
        >
          <ResourceGauge
            label="RAM"
            icon="ram"
            percent={props.ramPercent!}
            warnAt={85}
            failAt={95}
            testID="top-bar-ram"
            onPress={props.onCommands}
          />
          <ResourceGauge
            label="CPU"
            icon="cpu"
            percent={props.cpuPercent!}
            testID="top-bar-cpu"
            onPress={props.onCommands}
          />
        </View>
      </If>

      <View class="flex-row items-center gap-2">
        <If when={pendingCount() > 0}>
          <NshButton
            testID="top-bar-permissions"
            accessibilityLabel={`Permissions, ${pendingCount()} pending`}
            onPress={() => props.onPermissions?.()}
            class={pressableClass("default", "default", "label")}
          >
            <Icon name="shield" size={14} color="s-wait" decorative />
            <Text class="text-[13px] text-foreground">Permissions</Text>
            <Text
              testID="top-bar-permissions-count"
              class="min-w-[16px] h-4 px-1 rounded-(--radius-pill) bg-s-wait-bg text-[11px] font-semibold text-s-wait text-center leading-4"
            >
              {String(pendingCount())}
            </Text>
          </NshButton>
        </If>
        <If when={showNav() && props.showProjects && props.screen !== "projects"}>
          <Button
            icon="list"
            label="Projects"
            size="sm"
            variant="ghost"
            testID="nav-projects"
            onPress={props.onProjects}
          />
        </If>
        <If when={showNav() && props.screen !== "doctor"}>
          <Button
            icon="doctor"
            label="Providers"
            size="sm"
            variant="ghost"
            testID="nav-providers"
            onPress={props.onProviders}
          />
        </If>
        <If when={showNav() && props.screen !== "commands" && props.onCommands != null}>
          <Button
            icon="terminal"
            label="Commands"
            size="sm"
            variant="ghost"
            testID="nav-commands"
            onPress={props.onCommands}
          />
        </If>
        <If when={showNav() && props.screen !== "settings"}>
          <Button
            icon="sliders"
            label="Settings"
            size="sm"
            variant="ghost"
            testID="nav-settings"
            onPress={props.onSettings}
          />
        </If>
        <If when={showNav() && showDev() && props.screen !== "gallery"}>
          <Button
            label="Gallery"
            size="sm"
            variant="ghost"
            testID="nav-gallery"
            onPress={props.onGallery}
          />
        </If>
        <Button
          label="Panic"
          variant="danger"
          icon="power"
          testID="top-bar-panic"
          onPress={props.onPanic}
        />
      </View>
    </View>
  );
}
