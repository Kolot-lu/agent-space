import { setupProviderIsReady } from "../features/providers";
import { AppSettingsShell } from "../features/settings";
import { EmptyState } from "../ui";
import type { AppSession } from "./app-session";
import { LOCAL_DEVICE } from "./devices/model";
import { DevicesNeedsYou } from "./devices/device-bar";
import { openNeedsYouItem } from "./devices/open-item";
import { createNotifySettingsHost } from "./notifications";

/** App Settings in the shell's main area (needs a connected daemon). */
export function AppSettingsPage(props: { readonly session: AppSession }) {
  const session = props.session;
  return (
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
          localClient={session.localClient() ?? undefined}
          commands={session.commands}
          section={session.settingsSection()}
          onSectionChange={session.settingsSection.set}
          isReady={(provider) => setupProviderIsReady(session.providerSetup.statusOf(provider))}
          onSetupProvider={session.nav.openProviders}
          providerSetup={session.providerSetup}
          gitSetup={session.gitSetup}
          catalog={session.providers() ?? undefined}
          diagnostics={{
            report: session.report(),
            error: session.doctorError(),
            loading: session.doctorLoading(),
            onRecheck: session.recheckDoctor,
          }}
          reconnectDaemon={() => session.connectDaemon({ replaceClient: true })}
          projects={session.projects()}
          devices={{
            onDevicesChanged: session.refreshProjects,
            extra: (
              <DevicesNeedsYou
                devices={session.devices}
                onOpen={(item) => openNeedsYouItem(session, item)}
              />
            ),
          }}
          updates={
            session.updates.offered
              ? { controller: session.updates.controller, hub: session.updates.hub }
              : undefined
          }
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
  );
}
