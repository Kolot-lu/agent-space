import { Text, View } from "nsh";
import { setupProviderIsReady } from "../features/providers";
import { SidebarFrame, WorkspaceScreen } from "../features/workspace";
import type { AppSession } from "./app-session";
import { AppPages } from "./app-pages";
import { currentDevice } from "./devices/current-device";
import { ShellSidebarFooter } from "./sidebar/shell-footer";
import { SidebarTop } from "./sidebar/sidebar-top";

/**
 * The one layout of the app: sidebar on the left, the page on the right. With a project open,
 * its workspace owns the sidebar's project section and stays mounted while app pages show.
 */
export function ShellLayout(props: { readonly session: AppSession }) {
  const session = props.session;
  const openKeys = (): string[] => {
    const project = session.currentProject();
    return project != null && session.clientRef() != null ? [project.id] : [];
  };
  return (
    <View testID="app-shell-layout" class="flex-1 min-h-0 flex-col">
      <If when={session.createFollowUpError() != null && session.createFollowUpError() !== ""}>
        <View
          testID="create-followup-error"
          class="border-b border-destructive/30 bg-destructive/10 px-4 py-2"
        >
          <Text class="text-[13px] leading-[18px] text-destructive">
            {session.createFollowUpError()}
          </Text>
        </View>
      </If>
      <View class="flex-1 min-h-0 flex-row">
        <Each of={openKeys()} key={(id: string) => id}>
          {() => <ProjectShell session={session} />}
        </Each>
        <If when={openKeys().length === 0}>
          <SidebarFrame testID="app-sidebar">
            <SidebarTop session={session} />
            <View class="flex-1 min-h-0" />
            <ShellSidebarFooter session={session} />
          </SidebarFrame>
          <AppPages session={session} />
        </If>
      </View>
    </View>
  );
}

/** Open project: its workspace with the shell's sidebar parts; app pages fill its main area. */
function ProjectShell(props: { readonly session: AppSession }) {
  const session = props.session;
  const pageActive = (): boolean => session.screen() !== "workspace";
  return (
    <WorkspaceScreen
      project={session.currentProject()!}
      client={session.clientRef()!}
      device={currentDevice(session.devices.registry, session.clientRef()!, session.devices.forwards())}
      iconCache={session.iconCache() ?? undefined}
      commandsStore={session.commands}
      sessionsStore={session.sessions}
      sidebarTop={<SidebarTop session={session} />}
      sidebarFooter={<ShellSidebarFooter session={session} />}
      pageActive={pageActive()}
      onShowProject={session.nav.showWorkspace}
      onBack={session.goToProjects}
      onProviders={session.nav.openProviders}
      onSettings={() => session.openSettings("models")}
      onCommands={session.nav.openCommands}
      isReady={(provider) => setupProviderIsReady(session.providerSetup.statusOf(provider))}
      providerSetup={session.providerSetup}
      switcherOpen={session.quickSwitcherOpen()}
      onSwitcherOpenChange={(open) => session.quickSwitcherOpen.set(open)}
      bindPendingCount={session.bindPendingPermissionCount}
      onBindOpenFirstPending={session.bindOpenFirstPendingPermission}
      limits={session.limits.limits()}
      limitsNowMs={session.limits.nowMs()}
      onBindOpenWaitingAgent={session.bindOpenWaitingAgent}
      projectSettingsSection={session.projectSettingsSection()}
      onProjectSettingsSectionApplied={session.clearProjectSettingsSection}
      openMemory={session.openMemory()}
      onOpenMemoryApplied={session.clearOpenMemory}
      openQuestionId={session.questionToOpen()}
      onOpenQuestionApplied={session.clearQuestionToOpen}
      openTarget={session.targetToOpen()}
      onOpenTargetApplied={session.clearTargetToOpen}
    >
      <AppPages session={session} />
    </WorkspaceScreen>
  );
}
