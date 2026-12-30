import { View, cleanup, effect, keymap, lifecycle, signal, wakeCount } from "nsh";
import { NotifyHint } from "./notifications/notify-hint";
import { createLinkNotices } from "./devices/link-notices";
import {
  PanicDialog,
  PanicResultBanner,
  createPanicController,
} from "../features/panic";
import {
  MemoryAskDialog,
  MemoryWarnBanner,
  createMemoryGuardController,
} from "../features/memory-guard";
import {
  DiskStorageBanner,
  createDiskBannerController,
} from "../features/storage";
import { currentInstance } from "../api/instance";
import { isDevMode } from "../dev-mode";
import { setupProviderIsReady } from "../features/providers";
import { AppRoutes } from "./app-routes";
import type { AppSession } from "./app-session";
import type { UsageSummaryDto, UsageWindowDto } from "../generated";
import {
  OutdatedDaemonBanner,
  OutdatedDaemonConfirmSheet,
} from "./outdated-daemon";
import { CombinedNeedsYouDialog, createHeaderNeedsYou } from "./devices/header-needs-you";
import { openNeedsYouItem } from "./devices/open-item";
import {
  LinkBanners,
  SyncedNotes,
} from "./devices/device-banners";
import { TopBar } from "./top-bar";
import { BackgroundStatus, QuitDialog } from "./background";
import {
  ForceUpdateSheet,
  DeviceUpdateNote,
  MismatchBanner,
  RemoteMismatchNote,
  UpdateBanner,
} from "../features/updates";

/**
 * Top bar on every screen, banners, the routed layout (sidebar + page) and the Panic dialog.
 */
export function AppShell(props: { readonly session: AppSession }) {
  const session = props.session;
  const projectSwitcherOpen = signal(false);
  const needsYou = createHeaderNeedsYou({
    devices: session.devices,
    current: () => {
      const project = session.currentProjectId();
      return project == null ? null : { device: session.activeDevice(), project };
    },
    openCurrent: () => session.openFirstPendingPermission(),
  });
  const panic = createPanicController({
    getClient: () => session.clientRef(),
    getProjects: () => session.projects() ?? [],
  });
  const memoryGuard = createMemoryGuardController({
    getClient: () => session.clientRef(),
    getProjects: () => session.projects(),
    getAgents: () => null,
    onOpenResources: () => session.openSettings("resources"),
    getInput: () => ({
      load: session.commands.load(),
      limits: session.commands.limits(),
      runs: session.commands.runs(),
    }),
  });
  const diskBanner = createDiskBannerController({
    getClient: () => session.clientRef(),
    getProjects: () => session.projects(),
  });

  if (session.updates.offered) {
    cleanup(session.updates.app.start());
  }

  // A window that comes back, or a computer that wakes, reads the command list again: an event
  // the link dropped meanwhile cannot leave a killed command "Running" for good.
  effect(() => {
    const state = lifecycle();
    wakeCount();
    if (state === "active") {
      void session.commands.refresh();
    }
  });

  const unbindPanic = keymap.bind(
    { "mod+shift+escape": () => void panic.openDialog() },
    { when: "always" },
  );
  cleanup(unbindPanic);

  const linkNotices = createLinkNotices({
    entries: () => session.devices.registry.entries(),
    clientOf: (id) => session.devices.registry.client(id),
    active: () => session.activeDevice(),
  });

  function remoteDeviceName(): string | undefined {
    const project = session.currentProject();
    const entry = session.devices.registry.entry(session.activeDevice());
    return project != null && entry != null && !entry.local ? entry.name : undefined;
  }

  function load(): { ram: number; cpu: number } | null {
    const system = session.commands.load();
    if (system == null) {
      return null;
    }
    return {
      ram: system.ram_used_percent,
      cpu: system.cpu_percent,
    };
  }

  return (
    <View class="flex-1 bg-background">
      <TopBar
        screen={session.screen()}
        status={session.status()}
        detail={session.detail()}
        showBrand
        devMode={isDevMode()}
        devInstancePort={devInstancePort()}
        client={session.clientRef()}
        remoteDevice={remoteDeviceName()}
        serviceStatus={
          <BackgroundStatus
            background={session.background}
            onOpen={() => session.openSettings("resources")}
          />
        }
        project={session.currentProject()}
        projects={session.projects() ?? []}
        iconCache={session.iconCache() ?? undefined}
        ramPercent={load()?.ram ?? null}
        cpuPercent={load()?.cpu ?? null}
        pendingPermissionCount={needsYou.count()}
        limits={session.limits.limits()}
        limitsNowMs={session.limits.nowMs()}
        onLimitChipPress={(provider) => session.openFirstWaitingAgent(provider)}
        usage={session.accountUsage.usage()}
        usageProviders={session.providers() ?? []}
        isProviderReady={(provider) =>
          setupProviderIsReady(session.providerSetup.statusOf(provider))
        }
        usageNowMs={session.accountUsage.nowMs()}
        todayTokens={session.usage.summary()?.today ?? null}
        keptOut={keptOutOf(session.usage.summary(), session.usage.query().window)}
        onUsageOpen={() => {
          void session.accountUsage.refresh();
          void session.usage.refresh();
        }}
        showQuickSwitcher={session.screen() === "workspace"}
        projectSwitcherOpen={projectSwitcherOpen()}
        onProjectSwitcherOpenChange={(open) => projectSwitcherOpen.set(open)}
        onCommands={session.nav.openCommands}
        onGallery={session.nav.openGallery}
        onProjects={session.goToProjects}
        onNewProject={session.nav.newProject}
        onSelectProject={session.openProject}
        onQuickSwitcher={() => session.quickSwitcherOpen.set(true)}
        onPermissions={needsYou.press}
        onPanic={() => void panic.openDialog()}
      />
      <NotifyHint host={session.devices.notifyHost} waiting={needsYou.count()} />
      <LinkBanners
        notices={linkNotices()}
        onReconnect={(id) => {
          if (session.devices.isLocal(id)) {
            void session.connectDaemon();
          } else {
            void session.devices.reconnect(id);
          }
        }}
      />
      <SyncedNotes notes={session.devices.notes()} onDismiss={session.devices.dismissNote} />
      <If when={session.updates.offered}>
        <Each of={session.devices.registry.entries().filter((e) => e.updateAvailable)} key={(e) => e.id}>
          {(device) => (
            <DeviceUpdateNote
              deviceId={device().id}
              name={device().name}
              store={session.updates.hub.of(device().id, session.devices.registry.client(device().id))}
              permission={session.devices.registry.permissionOf(device().id)}
            />
          )}
        </Each>
        <MismatchBanner controller={session.updates.mismatch} />
        <Each
          of={session.devices.registry.entries().filter((e) => e.state === "incompatible")}
          key={(e) => e.id}
        >
          {(device) => (
            <RemoteMismatchNote
              deviceName={device().name}
              controller={session.updates.hub.mismatches.of(device().id)}
            />
          )}
        </Each>
        <UpdateBanner
          controller={session.updates.controller}
          onOpenAgent={(id) => session.openAgent(id)}
        />
      </If>
      <OutdatedDaemonBanner controller={session.outdatedDaemon} />
      <MemoryWarnBanner controller={memoryGuard} />
      <DiskStorageBanner
        disk={diskBanner.model()}
        onOpenStorage={() => {
          const disk = diskBanner.model();
          const project = session
            .projects()
            ?.find((item) => item.id === disk?.projectId);
          if (project != null) {
            session.openProjectStorage(project);
          }
        }}
      />
      <If when={panic.result() != null}>
        <PanicResultBanner
          result={panic.result()!}
          onDismiss={panic.dismissResult}
        />
      </If>
      <AppRoutes session={session} />
      <OutdatedDaemonConfirmSheet controller={session.outdatedDaemon} />
      <If when={session.updates.offered}>
        <ForceUpdateSheet controller={session.updates.controller} />
      </If>
      <PanicDialog
        open={panic.open()}
        preview={panic.preview()}
        busy={panic.busy()}
        error={panic.error()}
        onClose={panic.close}
        onConfirm={() => void panic.confirm()}
      />
      <MemoryAskDialog controller={memoryGuard} />
      <CombinedNeedsYouDialog
        header={needsYou}
        devices={session.devices}
        onOpenItem={(item) => openNeedsYouItem(session, item)}
      />
      <QuitDialog background={session.background} />
    </View>
  );
}

function keptOutOf(
  summary: UsageSummaryDto | null,
  window: UsageWindowDto,
): { raw: number; delivered: number; window: UsageWindowDto } | null {
  if (summary == null) {
    return null;
  }
  return {
    raw: summary.output_raw_bytes,
    delivered: summary.output_delivered_bytes,
    window,
  };
}

function devInstancePort(): number | undefined {
  const instance = currentInstance();
  return instance.isolated ? instance.uiPort : undefined;
}
