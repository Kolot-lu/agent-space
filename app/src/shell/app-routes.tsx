import { Text, View } from "nsh";
import { CommandsScreen } from "../features/commands";
import { ProvidersScreen, setupProviderIsReady } from "../features/providers";
import { GalleryScreen } from "../features/gallery/gallery-screen";
import { ProjectsScreen } from "../features/projects";
import { AppSettingsShell } from "../features/settings";
import { WorkspaceScreen } from "../features/workspace";
import { reviewChangesetId } from "../features/changesets";
import { EmptyState, LoadingIndicator } from "../ui";
import type { AppSession } from "./app-session";
import { ChangesetReviewHost } from "./changeset-review-host";
import { currentDevice } from "./devices/current-device";
import { LOCAL_DEVICE } from "./devices/model";
import { DevicesNeedsYou } from "./devices/device-bar";
import { openNeedsYouItem } from "./devices/open-item";
import { createNotifySettingsHost } from "./notifications";
import { projectDeviceList } from "./project-devices";

/**
 * Screen body under the top bar.
 *
 * Project identity must stay live: read `currentProject()` through `<If when>`
 * accessors so `project_saved` updates the header and settings without remounting.
 */
export function AppRoutes(props: { readonly session: AppSession }) {
  const session = props.session;
  return (
    <View class="flex-1">
      <If when={session.screen() === "starting"}>
        <View testID="app-starting" class="flex-1 items-center justify-center bg-background">
          <LoadingIndicator label="Starting" />
        </View>
      </If>
      <If when={session.screen() === "doctor"}>
        <ProvidersScreen
          store={session.providerSetup}
          catalog={session.providers() ?? undefined}
          doctorReport={session.report()}
          doctorError={session.doctorError()}
          daemonMissing={session.daemonMissing()}
          doctorLoading={session.doctorLoading()}
          onRecheckDoctor={session.recheckDoctor}
          onRetryDaemon={() => void session.connectDaemon()}
          onContinue={session.goToProjects}
          onManage={() => session.openSettings("providers")}
        />
      </If>
      <If when={session.screen() === "projects"}>
        <ProjectsScreen
          projects={session.visibleProjects()}
          devices={projectDeviceList(session.devices.registry.entries())}
          deviceOfProject={(project) =>
            projectDeviceList(session.devices.registry.entries()).find(
              (d) => d.id === session.projectDevice(project.id),
            )
          }
          targetDevice={session.newProjectDevice()}
          onTargetDeviceChange={session.newProjectDevice.set}
          clientFor={(id) => session.devices.registry.client(id)}
          error={session.projectsError()}
          loading={session.projectsLoading()}
          currentProjectId={session.currentProjectId()}
          onRefresh={session.refreshProjects}
          onOpen={session.openProject}
          client={session.clientRef()}
          onCreated={session.onProjectCreated}
          iconCache={session.iconCache() ?? undefined}
        />
      </If>
      <If when={session.screen() === "workspace"}>
        <View class="flex-1">
          <If
            when={
              session.createFollowUpError() != null &&
              session.createFollowUpError() !== ""
            }
          >
            <View
              testID="create-followup-error"
              class="border-b border-destructive/30 bg-destructive/10 px-4 py-2"
            >
              <Text class="text-[13px] leading-[18px] text-destructive">
                {session.createFollowUpError()}
              </Text>
            </View>
          </If>
          <If when={session.currentProject()} else={<WorkspaceMissing />}>
            {(project) => (
              <If when={session.clientRef()} else={<WorkspaceMissing />}>
                {(client) => (
                  <If
                    when={reviewChangesetId()}
                    else={
                      <WorkspaceScreen
                        project={project()}
                        client={client()}
                        device={currentDevice(
                          session.devices.registry,
                          client(),
                          session.devices.forwards(),
                        )}
                        iconCache={session.iconCache() ?? undefined}
                        commandsStore={session.commands}
                        sessionsStore={session.sessions}
                        onBack={session.goToProjects}
                        onProviders={() => session.screen.set("doctor")}
                        onSettings={() => session.openSettings("models")}
                        onCommands={() => session.screen.set("commands")}
                        isReady={(provider) =>
                          setupProviderIsReady(
                            session.providerSetup.statusOf(provider),
                          )
                        }
                        providerSetup={session.providerSetup}
                        switcherOpen={session.quickSwitcherOpen()}
                        onSwitcherOpenChange={(open) =>
                          session.quickSwitcherOpen.set(open)
                        }
                        onPendingCountChange={session.setPendingPermissionCount}
                        onBindOpenFirstPending={
                          session.bindOpenFirstPendingPermission
                        }
                        limits={session.limits.limits()}
                        limitsNowMs={session.limits.nowMs()}
                        onBindOpenWaitingAgent={session.bindOpenWaitingAgent}
                        projectSettingsSection={session.projectSettingsSection()}
                        onProjectSettingsSectionApplied={
                          session.clearProjectSettingsSection
                        }
                        openMemory={session.openMemory()}
                        onOpenMemoryApplied={session.clearOpenMemory}
                      />
                    }
                  >
                    <ChangesetReviewHost
                      project={project()}
                      client={client()}
                    />
                  </If>
                )}
              </If>
            )}
          </If>
        </View>
      </If>
      <If when={session.screen() === "gallery"}>
        <GalleryScreen />
      </If>
      <If when={session.screen() === "settings"}>
        <If
          when={session.clientRef()}
          else={
            <EmptyState
              testID="settings-unavailable"
              title="Daemon unreachable"
              description="Settings open once the daemon is connected."
            />
          }
        >
          {(client) => (
            <AppSettingsShell
              client={client()}
              commands={session.commands}
              section={session.settingsSection()}
              onSectionChange={session.settingsSection.set}
              isReady={(provider) =>
                setupProviderIsReady(session.providerSetup.statusOf(provider))
              }
              onSetupProvider={() => session.screen.set("doctor")}
              providerSetup={session.providerSetup}
              catalog={session.providers() ?? undefined}
              diagnostics={{
                report: session.report(),
                error: session.doctorError(),
                loading: session.doctorLoading(),
                onRecheck: session.recheckDoctor,
              }}
              reconnectDaemon={() => session.connectDaemon()}
              projects={session.projects()}
              devices={{
                extra: (
                  <DevicesNeedsYou
                    devices={session.devices}
                    onOpen={(item) => openNeedsYouItem(session, item)}
                  />
                ),
              }}
              updates={{ controller: session.updates.controller, hub: session.updates.hub }}
              clientOfDevice={(id) => session.devices.registry.client(id)}
              notifications={createNotifySettingsHost(session.devices.notifyHost, session.devices)}
              currentProject={session.currentProject()}
              onOpenProjectStorage={session.openProjectStorage}
              onOpenProjectMemory={session.openProjectMemory}
              background={{
                model: session.background,
                connected: session.status() === "open",
                liveAgents:
                  session.activeDevice() === LOCAL_DEVICE
                    ? (session.sessions.slots()?.live ?? null)
                    : null,
              }}
            />
          )}
        </If>
      </If>
      <If when={session.screen() === "commands"}>
        <If
          when={session.clientRef()}
          else={
            <EmptyState
              testID="commands-unavailable"
              title="Daemon unreachable"
              description="The command queue opens once the daemon is connected."
            />
          }
        >
          {(client) => (
            <CommandsScreen
              client={client()}
              store={session.commands}
              projects={session.projects()}
            />
          )}
        </If>
      </If>
    </View>
  );
}

function WorkspaceMissing() {
  return (
    <View
      testID="workspace-missing"
      class="flex-1 items-center justify-center"
    >
      <Text class="text-[13px] text-muted-foreground">No project open</Text>
    </View>
  );
}
