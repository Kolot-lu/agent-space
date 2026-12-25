import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import { ResolvedProjectIcon } from "../../features/projects";
import { SidebarBrand } from "../../features/workspace";
import type { ProjectIconCache } from "../../api";
import type { Project } from "../../generated";
import { IconButton, SideItem } from "../../ui";
import type { AppSession } from "../app-session";
import { DeviceSwitcher } from "../devices/device-switcher";
import { sidebarProjects } from "./sidebar-projects";

/**
 * Shell part of the sidebar: brand, device switcher, Projects (at most three + View all).
 */
export function SidebarTop(props: { readonly session: AppSession }) {
  const session = props.session;
  const devices = session.devices;
  const listed = (): Project[] =>
    sidebarProjects(
      session.visibleProjects() ?? [],
      session.currentProjectId(),
      session.recentProjects.ids(),
    );
  const hasRemote = (): boolean => devices.hasRemote();
  const deviceName = (project: Project): string | null => {
    if (!hasRemote()) {
      return null;
    }
    return devices.registry.entry(session.projectDevice(project.id))?.name ?? null;
  };
  return (
    <View testID="app-sidebar-top" class="flex-none">
      <SidebarBrand onPress={session.goToProjects} />
      <View class="pb-2">
        <DeviceSwitcher
          variant="sidebar"
          entries={devices.registry.entries()}
          selected={devices.filter()}
          nowMs={Date.now()}
          onSelect={devices.select}
          onAddDevice={() => session.openSettings("devices")}
        />
      </View>
      <View class="flex-row items-center pl-2 pr-1 pt-0.5 pb-1">
        <NshButton
          testID="sidebar-projects-caption"
          accessibilityLabel="All projects"
          onPress={session.goToProjects}
          class="flex-1 min-w-0"
        >
          <Text class="text-[11px] leading-[14px] font-semibold uppercase tracking-wider text-fg-3">
            Projects
          </Text>
        </NshButton>
        <IconButton
          icon="plus"
          size="sm"
          variant="ghost"
          accessibilityLabel="New project"
          testID="sidebar-new-project"
          onPress={session.nav.newProject}
        />
      </View>
      <View testID="sidebar-projects" class="gap-px">
        <Each of={listed()} key={(project: Project) => project.id}>
          {(project) => (
            <SidebarProjectRow
              project={project()}
              current={project().id === session.currentProjectId()}
              inProject={session.screen() === "workspace"}
              device={deviceName(project())}
              pending={
                project().id === session.currentProjectId() ? session.pendingPermissionCount() : 0
              }
              iconCache={session.iconCache() ?? undefined}
              onOpen={() => session.openProject(project())}
            />
          )}
        </Each>
      </View>
      <SideItem
        icon="grid"
        label="View all projects"
        selected={session.screen() === "projects"}
        testID="sidebar-view-all-projects"
        onPress={session.goToProjects}
      />
    </View>
  );
}

function SidebarProjectRow(props: {
  readonly project: Project;
  readonly current: boolean;
  /** The open project's own pages fill the main area (highlight it). */
  readonly inProject: boolean;
  readonly device: string | null;
  readonly pending: number;
  readonly iconCache?: ProjectIconCache;
  readonly onOpen: () => void;
}) {
  return (
    <NshButton
      testID={`sidebar-project-${props.project.id}`}
      accessibilityLabel={
        props.current ? `${props.project.name}, open project` : `Open ${props.project.name}`
      }
      selected={props.current && props.inProject}
      onPress={props.onOpen}
      class="flex-row items-center gap-[7px] h-[30px] px-2 rounded-(--radius) min-w-0 hover:bg-surface-3 active:bg-surface-2 selected:bg-surface-3"
    >
      <ResolvedProjectIcon project={props.project} size={16} iconCache={props.iconCache} />
      <Text
        class={[
          "min-w-0 shrink text-[13px] text-sidebar-foreground truncate",
          props.current ? "font-semibold" : "font-medium",
        ].join(" ")}
      >
        {props.project.name}
      </Text>
      <If when={props.device}>
        {(name) => (
          <Text class="flex-none h-4 px-[5px] rounded-(--radius-pill) border border-border text-[10px] leading-[14px] text-fg-2">
            {name()}
          </Text>
        )}
      </If>
      <View class="flex-1" />
      <If when={props.pending > 0}>
        <Text
          testID={`sidebar-project-pending-${props.project.id}`}
          accessibilityLabel={`${props.pending} permission requests waiting`}
          class="min-w-[18px] h-4 px-[5px] rounded-(--radius-pill) bg-s-wait text-[10.5px] font-bold text-badge-fg text-center leading-4"
        >
          {String(props.pending)}
        </Text>
      </If>
    </NshButton>
  );
}
