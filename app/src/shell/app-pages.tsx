import { Text, View } from "nsh";
import { reviewChangesetId } from "../features/changesets";
import { CommandsScreen } from "../features/commands";
import { GalleryScreen } from "../features/gallery/gallery-screen";
import { ProjectsScreen } from "../features/projects";
import { EmptyState } from "../ui";
import type { AppSession } from "./app-session";
import { AppSettingsPage } from "./app-settings-page";
import { ChangesetReviewHost } from "./changeset-review-host";
import { projectDeviceList } from "./project-devices";
import { SessionProviders } from "./session-providers";

/**
 * Main area of the shell for every page that is not the open project's own panes.
 */
export function AppPages(props: { readonly session: AppSession }) {
  const session = props.session;
  const devices = () => projectDeviceList(session.devices.registry.entries());
  return (
    <View testID="app-page" class="flex-1 min-w-0 min-h-0 bg-background">
      <If when={session.screen() === "doctor"}>
        <SessionProviders session={session} variant="page" />
      </If>
      <If when={session.screen() === "projects"}>
        <ProjectsScreen
          projects={session.visibleProjects()}
          devices={devices()}
          deviceOfProject={(project) =>
            devices().find((d) => d.id === session.projectDevice(project.id))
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
          openCreate={session.nav.newProjectRequested()}
          onOpenCreateApplied={() => session.nav.newProjectRequested.set(false)}
        />
      </If>
      <If when={session.screen() === "workspace"}>
        <WorkspacePage session={session} />
      </If>
      <If when={session.screen() === "gallery"}>
        <GalleryScreen />
      </If>
      <If when={session.screen() === "settings"}>
        <AppSettingsPage session={session} />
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
            <CommandsScreen client={client()} store={session.commands} projects={session.projects()} />
          )}
        </If>
      </If>
    </View>
  );
}

/** Workspace screen without its panes: a change set under review, or no project to show. */
function WorkspacePage(props: { readonly session: AppSession }) {
  const session = props.session;
  return (
    <View class="flex-1">
      <If
        when={reviewChangesetId() != null && session.currentProject() != null && session.clientRef() != null}
        else={<WorkspaceMissing />}
      >
        <ChangesetReviewHost project={session.currentProject()!} client={session.clientRef()!} />
      </If>
    </View>
  );
}

function WorkspaceMissing() {
  return (
    <View testID="workspace-missing" class="flex-1 items-center justify-center">
      <Text class="text-[13px] text-muted-foreground">No project open</Text>
    </View>
  );
}
