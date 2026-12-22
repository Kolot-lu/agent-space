import { View, cleanup, effect, keymap, signal, untracked } from "nsh";
import { providersAllowContinue } from "../features/providers";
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
import { isDevMode } from "../dev-mode";
import { AppRoutes } from "./app-routes";
import type { AppSession } from "./app-session";
import type { UsageSummaryDto, UsageWindowDto } from "../generated";
import {
  OutdatedDaemonBanner,
  OutdatedDaemonConfirmSheet,
} from "./outdated-daemon";
import { TopBar } from "./top-bar";

/**
 * Top bar on every screen + routed content + Panic dialog (daemon preview/confirm).
 */
export function AppShell(props: { readonly session: AppSession }) {
  const session = props.session;
  const projectSwitcherOpen = signal(false);
  const panic = createPanicController({
    getClient: () => session.clientRef(),
    getProjects: () => session.projects() ?? [],
  });
  const memoryGuard = createMemoryGuardController({
    getClient: () => session.clientRef(),
    getProjects: () => session.projects(),
    getAgents: () => null,
    onOpenResources: () => session.openSettings("resources"),
  });
  const diskBanner = createDiskBannerController({
    getClient: () => session.clientRef(),
    getProjects: () => session.projects(),
  });

  const unbindPanic = keymap.bind(
    { "mod+shift+escape": () => void panic.openDialog() },
    { when: "always" },
  );
  cleanup(unbindPanic);

  effect(() => {
    const load = session.commands.load();
    const limits = session.commands.limits();
    const runs = session.commands.runs();
    untracked(() => {
      memoryGuard.sync({ load, limits, runs });
    });
  });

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
        client={session.clientRef()}
        showProjects={providersAllowContinue(session.providerSetup.statuses())}
        project={session.currentProject()}
        projects={session.projects() ?? []}
        iconCache={session.iconCache() ?? undefined}
        ramPercent={load()?.ram ?? null}
        cpuPercent={load()?.cpu ?? null}
        pendingPermissionCount={session.pendingPermissionCount()}
        limits={session.limits.limits()}
        limitsNowMs={session.limits.nowMs()}
        onLimitChipPress={(provider) => session.openFirstWaitingAgent(provider)}
        usage={session.accountUsage.usage()}
        usageProviders={session.providers() ?? []}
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
        onProviders={() => session.screen.set("doctor")}
        onSettings={() => session.openSettings("models")}
        onCommands={() => session.screen.set("commands")}
        onGallery={() => session.screen.set("gallery")}
        onProjects={session.goToProjects}
        onNewProject={session.goToProjects}
        onSelectProject={session.openProject}
        onQuickSwitcher={() => session.quickSwitcherOpen.set(true)}
        onPermissions={() => session.openFirstPendingPermission()}
        onPanic={() => void panic.openDialog()}
      />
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
      <PanicDialog
        open={panic.open()}
        preview={panic.preview()}
        busy={panic.busy()}
        error={panic.error()}
        onClose={panic.close}
        onConfirm={() => void panic.confirm()}
      />
      <MemoryAskDialog controller={memoryGuard} />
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
