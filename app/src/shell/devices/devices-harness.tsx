import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createFakeSidecar } from "../../api";
import { ProjectsScreen } from "../../features/projects";
import type { Command, CommandOutput, Project } from "../../generated";
import { TopBar } from "../top-bar";
import { projectDeviceList } from "../project-devices";
import { SidebarFrame } from "../../features/workspace";
import { CombinedNeedsYouDialog, createHeaderNeedsYou } from "./header-needs-you";
import { DeviceBar } from "./device-bar";
import { DeviceSwitcher } from "./device-switcher";
import { LinkBanners, SyncedNotes } from "./device-banners";
import { createLinkNotices } from "./link-notices";
import { createDeviceSession } from "./device-session";
import { createFakeDevice, type FakeDevice } from "./fake-device";
import { HOME_PC, permission, project, question, VPS } from "./fixtures";
import { LOCAL_DEVICE } from "./model";

export type DevicesHarnessMode =
  | "switcher"
  | "sidebar"
  | "offline"
  | "synced"
  | "needs-you"
  | "new-remote";

const LOCAL_PROJECT = project("p-local", "agent-space", "/Users/me/code/agent-space");
const VPS_PROJECT = project("p-vps", "shop-api", "/home/deploy/shop-api");
const HOME_PROJECT = project("p-home", "landing", "/home/dev/landing");
const NOW = 1_700_000_600_000;

const gitScan = (root: string) => ({
  root,
  root_is_repo: true,
  repos: [{ path: root, has_commits: true, default_branch: "main" }],
  has_other_files: false,
});

function answers(device: "local" | "vps"): (command: Command) => CommandOutput {
  return (command) => {
    switch (command.type) {
      case "list_projects":
        return { type: "projects", projects: [device === "local" ? LOCAL_PROJECT : VPS_PROJECT] };
      case "list_pending_permissions":
        return {
          type: "permissions",
          requests: device === "vps" ? [permission("perm-1", "agent-1", "Run `cargo test` in shop-api", NOW - 9 * 60_000)] : [],
        };
      case "list_questions":
        return {
          type: "questions",
          questions: device === "vps" ? [question("q-1", VPS_PROJECT.id, "Which region should the staging database use?", NOW - 4 * 60_000)] : [],
        };
      case "browse_dirs":
        return {
          type: "dir_listing",
          path: command.path ?? "/home/deploy",
          parent: command.path == null ? undefined : "/home/deploy",
          entries: [
            { name: "shop-api", path: "/home/deploy/shop-api", is_git: true },
            { name: "notes", path: "/home/deploy/notes", is_git: false },
            { name: "scratch", path: "/home/deploy/scratch", is_git: false },
          ],
        };
      case "create_dir":
        return { type: "dir_listing", path: `${command.parent}/${command.name}`, parent: command.parent, entries: [] };
      case "clone_repo":
        return { type: "cloned_repo", path: command.into };
      case "inspect_folder":
        return { type: "folder_scan", scan: gitScan(command.path) } as unknown as CommandOutput;
      default:
        return { type: "done" };
    }
  };
}

function started(fake: FakeDevice, delayMs = 10): FakeDevice {
  fake.client.start();
  setTimeout(() => fake.welcome(), delayMs);
  return fake;
}

/** Real top bar, switcher, banners and projects screen on a fake sidecar and fake daemons. */
export function mountDevicesHarness(mode: DevicesHarnessMode): void {
  function Harness() {
    const ready = signal(false);
    const log = signal("");
    const local = started(createFakeDevice({ answer: answers("local") }));
    const sidecar = createFakeSidecar({
      devices: [VPS, HOME_PC],
      statuses: {
        [VPS.id]: { state: "online", path: "iroh_direct", rtt_ms: 38 },
        [HOME_PC.id]: { state: "offline", since: NOW - 2 * 3_600_000, error: "connection timed out" },
      },
    });
    const target = signal(mode === "new-remote" ? VPS.id : LOCAL_DEVICE);
    const devices = createDeviceSession({
      localName: "This Mac",
      localClient: () => local.client,
      localVersion: () => "1.0.0",
      connect: async () => ({ sidecar, token: "t" }),
      createClient: (device, hooks) =>
        started(
          createFakeDevice({
            device: device.id,
            answer: answers("vps"),
            refuse: (command) =>
              command.type === "create_dir" && command.name === "taken"
                ? "a file or folder named \"taken\" already exists here"
                : null,
            onWelcome: hooks.onWelcome,
            onOutcome: hooks.onOutcome,
          }),
        ).client,
    });
    void (async () => {
      await new Promise((resolve) => setTimeout(resolve, 30));
      await devices.start();
      await new Promise((resolve) => setTimeout(resolve, 150));
      if (mode === "synced") {
        devices.notes.set([{ device: VPS.id, deviceName: "vps-hetzner", events: 128, needsYou: 2 }]);
      }
      ready.set(true);
    })();
    const linkNotices = createLinkNotices({
      entries: () => devices.registry.entries(),
      clientOf: (id) => devices.registry.client(id),
      active: () => LOCAL_DEVICE,
    });
    const header = createHeaderNeedsYou({
      devices,
      current: () => null,
      openCurrent: () => log.set("open-current"),
    });
    const projects: Project[] = [LOCAL_PROJECT, VPS_PROJECT, HOME_PROJECT];
    const deviceIds: Record<string, string> = {
      "p-local": LOCAL_DEVICE,
      "p-vps": VPS.id,
      "p-home": HOME_PC.id,
    };
    return (
      <View class="flex-1 bg-background">
        <If when={ready()}>
          <View class="flex-1">
            <TopBar
              screen="projects"
              status="open"
              detail=""
              showBrand
              devMode={false}
              deviceSwitcher={
                mode === "sidebar" ? undefined : (
                  <DeviceBar
                    devices={devices}
                    nowMs={NOW}
                    onAddDevice={() => log.set("add-device")}
                  />
                )
              }
              pendingPermissionCount={header.count()}
              onPermissions={header.press}
              onGallery={() => undefined}
              onProjects={() => undefined}
              onPanic={() => undefined}
            />
            <CombinedNeedsYouDialog
              header={header}
              devices={devices}
              onOpenItem={(item) => log.set(`open:${item.device}:${item.project}`)}
            />
            <LinkBanners notices={linkNotices()} />
            <SyncedNotes notes={devices.notes()} onDismiss={devices.dismissNote} />
            <View class="flex-1 flex-row min-h-0">
              <If when={mode === "sidebar"}>
                <SidebarFrame testID="devices-harness-sidebar">
                  <DeviceSwitcher
                    variant="sidebar"
                    entries={devices.registry.entries()}
                    selected={devices.filter()}
                    nowMs={NOW}
                    onSelect={devices.select}
                    onAddDevice={() => log.set("add-device")}
                  />
                </SidebarFrame>
              </If>
              <ProjectsScreen
                projects={projects}
                devices={projectDeviceList(devices.registry.entries())}
                deviceOfProject={(p) =>
                  projectDeviceList(devices.registry.entries()).find((d) => d.id === deviceIds[p.id])
                }
                targetDevice={target()}
                onTargetDeviceChange={target.set}
                clientFor={(id) => devices.registry.client(id)}
                client={local.client}
              />
            </View>
            <Text testID="devices-harness-log" class="px-2 text-[11px] text-muted-foreground">
              {log()}
            </Text>
          </View>
        </If>
      </View>
    );
  }
  mount(() => (
    <Window id="main" title="Devices">
      <Harness />
    </Window>
  ));
}
