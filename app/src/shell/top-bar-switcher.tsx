import { Scroll, Text, View, cleanup, effect, signal } from "nsh";
import { Button as NshButton, Popover } from "nsh/base";
import { getAutonomy, type DaemonClient, type ProjectIconCache } from "../api";
import type { Project, ProjectId } from "../generated";
import { mapLimit } from "../features/autonomy/autonomy-pool";
import { ResolvedProjectIcon } from "../features/projects";
import { Button, Chip, Icon, TextInput } from "../ui";
import { createControlledOpen } from "../ui/controlled-open";

export type TopBarSwitcherProps = {
  readonly project: Project;
  readonly projects: readonly Project[];
  readonly client?: DaemonClient | null;
  readonly iconCache?: ProjectIconCache;
  readonly open?: boolean;
  readonly onOpenChange?: (open: boolean) => void;
  readonly onSelectProject: (project: Project) => void;
  readonly onAllProjects: () => void;
  readonly onNewProject: () => void;
};

/**
 * Project switcher trigger + menu (design TopBar, state I).
 */
export function TopBarSwitcher(props: TopBarSwitcherProps) {
  const query = signal("");
  const stoppedIds = signal<ReadonlySet<string>>(new Set());
  const { isOpen, setOpen: setOpenFlag } = createControlledOpen(props);
  effect(() => {
    if (!isOpen()) {
      return;
    }
    const client = props.client;
    const projects = props.projects;
    // Written after this run: the effect must not write a signal itself.
    queueMicrotask(() => stoppedIds.set(new Set()));
    if (client == null) {
      return;
    }
    let cancelled = false;
    cleanup(() => {
      cancelled = true;
    });
    void mapLimit(projects, 4, async (project) => {
      try {
        const snap = await getAutonomy(client, project.id);
        if (cancelled) {
          return;
        }
        stoppedIds.update((ids) => {
          const next = new Set(ids);
          if (snap.state.kind === "stopped") {
            next.add(project.id);
          } else {
            next.delete(project.id);
          }
          return next;
        });
      } catch {
        // Keep the project list usable when one autonomy read fails.
      }
    });
  });
  const setOpen = (next: boolean): void => {
    setOpenFlag(next);
    if (!next) {
      query.set("");
    }
  };

  function filtered(): readonly Project[] {
    const q = query().trim().toLowerCase();
    if (q === "") {
      return props.projects;
    }
    return props.projects.filter((project) => matchesQuery(project, q));
  }

  function pick(project: Project): void {
    setOpen(false);
    props.onSelectProject(project);
  }

  return (
    <Popover
      open={isOpen()}
      onOpenChange={(event) => setOpen(event.open)}
      placement="bottom"
      align="start"
      offset={6}
      margin={8}
      popupClass="w-[380px] rounded-(--radius-panel) border border-border bg-popover p-1.5 shadow-sm transition-opacity duration-150 ease-out"
      popupStartingClass="opacity-0"
      popupEndingClass="opacity-0"
      trigger={
        <NshButton
          testID="top-bar-project-switcher"
          accessibilityLabel={`Switch project, current ${props.project.name}`}
          accessibilityHint={props.project.description}
          hasPopup
          expanded={isOpen()}
          class="flex-row items-center gap-1.5 h-(--control-h-sm) px-1.5 rounded-(--radius-sm) hover:bg-surface-3 active:bg-surface-2"
        >
          <ResolvedProjectIcon
            project={props.project}
            size={18}
            iconCache={props.iconCache}
            testID="top-bar-project-icon"
          />
          <Text class="text-[13px] font-semibold text-foreground">
            {props.project.name}
          </Text>
          <Icon name="chev-down" size={12} color="fg-2" decorative />
        </NshButton>
      }
    >
      <View testID="top-bar-project-menu" class="gap-0.5">
        <View class="relative mx-0.5 mb-1.5">
          <View class="absolute left-2.5 top-2 z-10 pointer-events-none">
            <Icon name="search" size={12} color="fg-3" decorative />
          </View>
          <TextInput
            testID="top-bar-project-search"
            value={query()}
            onChange={(value) => query.set(value)}
            placeholder="Find a project"
            accessibilityLabel="Find a project"
            class="pl-7"
          />
        </View>
        <Scroll class="max-h-[320px]" contentClass="gap-0.5">
          <Each of={filtered()} key={(project: Project) => project.id}>
            {(project) => (
              <ProjectMenuRow
                project={project()}
                currentId={props.project.id}
                iconCache={props.iconCache}
                stopped={stoppedIds().has(project().id)}
                onPress={() => pick(project())}
              />
            )}
          </Each>
        </Scroll>
        <View class="h-px bg-border mx-0.5 my-1" />
        <MenuAction
          testID="top-bar-all-projects"
          icon="grid"
          label="All projects"
          onPress={() => {
            setOpen(false);
            props.onAllProjects();
          }}
        />
        <MenuAction
          testID="top-bar-new-project"
          icon="plus"
          label="New project…"
          onPress={() => {
            setOpen(false);
            props.onNewProject();
          }}
        />
      </View>
    </Popover>
  );
}

function matchesQuery(project: Project, query: string): boolean {
  const hay = `${project.name} ${project.description ?? ""} ${project.root}`.toLowerCase();
  return hay.includes(query);
}

function ProjectMenuRow(props: {
  readonly project: Project;
  readonly currentId: ProjectId;
  readonly iconCache?: ProjectIconCache;
  readonly stopped?: boolean;
  readonly onPress: () => void;
}) {
  const selected = props.project.id === props.currentId;
  return (
    <NshButton
      testID={`top-bar-project-${props.project.id}`}
      onPress={props.onPress}
      selected={selected}
      class={[
        "flex-row items-start gap-2.5 px-2 py-1.5 rounded-(--radius)",
        "hover:bg-surface-2 active:bg-surface-3 selected:bg-surface-3",
      ].join(" ")}
    >
      <ResolvedProjectIcon
        project={props.project}
        size={28}
        iconCache={props.iconCache}
      />
      <View class="flex-1 min-w-0 gap-0.5">
        <Text class="text-[13px] font-semibold text-foreground truncate">
          {props.project.name}
        </Text>
        <If
          when={
            props.project.description != null && props.project.description !== ""
          }
        >
          <Text class="text-[12px] leading-[16px] text-muted-foreground truncate">
            {props.project.description}
          </Text>
        </If>
      </View>
      <If when={props.stopped === true}>
        <Chip
          label="Stopped"
          tone="warning"
          testID={`top-bar-project-stopped-${props.project.id}`}
        />
      </If>
      <If when={selected}>
        <Icon name="check" size={12} color="accent" decorative />
      </If>
    </NshButton>
  );
}

function MenuAction(props: {
  readonly testID: string;
  readonly icon: "grid" | "plus";
  readonly label: string;
  readonly onPress: () => void;
}) {
  return (
    <Button
      testID={props.testID}
      icon={props.icon}
      label={props.label}
      variant="ghost"
      size="sm"
      class="w-full justify-start"
      onPress={props.onPress}
    />
  );
}
