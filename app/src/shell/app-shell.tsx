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
import { isDevMode } from "../dev-mode";
import { AppRoutes } from "./app-routes";
import type { AppSession } from "./app-session";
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
        onUsageOpen={() => void session.accountUsage.refresh()}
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
