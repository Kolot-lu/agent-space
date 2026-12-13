import { Scroll, Text, View, signal } from "nsh";
import { Dialog } from "nsh/base";
import { FolderPicker } from "folder-picker";
import type { Project, ProjectId } from "../../generated";
import { Badge, Button, EmptyState, ListItem, Panel, TextInput } from "../../ui";

export type PickFolderFn = (title?: string) => Promise<string | null>;

export type CreateProjectInput = {
  readonly name: string;
  readonly path: string;
};

export type ProjectsScreenProps = {
  /** Live or mocked projects; null while the first load has no data yet. */
  readonly projects: readonly Project[] | null;
  /** Daemon / request failure — EmptyState instead of the list. */
  readonly error?: string | null;
  /** True while a list_projects request is in flight. */
  readonly loading?: boolean;
  /** Project marked open in app state. */
  readonly currentProjectId?: ProjectId | null;
  readonly onRefresh?: () => void;
  readonly onOpen?: (project: Project) => void;
  /** Submits create_project; resolve on success, reject/throw with a message on failure. */
  readonly onCreate?: (input: CreateProjectInput) => void | Promise<void>;
  /** Injected for tests; defaults to FolderPicker.pickFolder. */
  readonly pickFolder?: PickFolderFn;
};

const FOLDER_PICK_TITLE = "Open project";

/**
 * Projects list / create / open. Styling via ui primitives.
 */
export function ProjectsScreen(props: ProjectsScreenProps) {
  const sheetOpen = signal(false);
  const draftName = signal("");
  const draftPath = signal("");
  const createBusy = signal(false);
  const createError = signal<string | null>(null);
  const pickBusy = signal(false);

  function resolvePickFolder(): PickFolderFn {
    return props.pickFolder ?? ((title) => FolderPicker.pickFolder(title ?? null));
  }

  function openSheet(): void {
    createError.set(null);
    sheetOpen.set(true);
  }

  function closeSheet(): void {
    if (createBusy()) {
      return;
    }
    sheetOpen.set(false);
    createError.set(null);
  }

  async function browseFolder(): Promise<void> {
    pickBusy.set(true);
    createError.set(null);
    try {
      const chosen = await resolvePickFolder()(FOLDER_PICK_TITLE);
      if (chosen == null) {
        return;
      }
      draftPath.set(chosen);
      if (draftName().trim() === "") {
        const base = folderBaseName(chosen);
        if (base !== "") {
          draftName.set(base);
        }
      }
    } catch (err) {
      createError.set(err instanceof Error ? err.message : String(err));
    } finally {
      pickBusy.set(false);
    }
  }

  async function submitCreate(): Promise<void> {
    const name = draftName().trim();
    const path = draftPath().trim();
    if (name === "" || path === "") {
      createError.set("Name and folder are required.");
      return;
    }
    if (props.onCreate == null) {
      createError.set("Create is unavailable.");
      return;
    }
    createBusy.set(true);
    createError.set(null);
    try {
      await props.onCreate({ name, path });
      draftName.set("");
      draftPath.set("");
      sheetOpen.set(false);
    } catch (err) {
      createError.set(err instanceof Error ? err.message : String(err));
    } finally {
      createBusy.set(false);
    }
  }

  function countLabel(): string {
    const list = props.projects;
    if (list == null) {
      return "Loading projects…";
    }
    return `${list.length} project${list.length === 1 ? "" : "s"}`;
  }

  function currentName(): string {
    const id = props.currentProjectId;
    if (id == null) {
      return "";
    }
    return props.projects?.find((p) => p.id === id)?.name ?? id;
  }

  function isSelected(id: ProjectId): boolean {
    return props.currentProjectId != null && props.currentProjectId === id;
  }

  return (
    <View testID="projects-root" class="flex-1 bg-background">
      <Scroll class="flex-1" contentClass="items-center px-6 py-8">
        <View class="w-full max-w-[860px] gap-5">
          <View class="flex-row items-center gap-3 flex-wrap">
            <View class="flex-1 gap-1 min-w-[200px]">
              <Text
                testID="projects-title"
                class="text-[20px] leading-[26px] font-semibold text-foreground"
              >
                Projects
              </Text>
              <Text testID="projects-subtitle" class="text-[13px] leading-[18px] text-muted-foreground">
                {countLabel()}
              </Text>
            </View>
            <Button
              label="Refresh"
              size="sm"
              testID="projects-refresh"
              onPress={props.onRefresh}
              disabled={props.loading === true}
              busy={props.loading === true}
            />
            <Button
              label="New project"
              variant="primary"
              testID="projects-new"
              onPress={openSheet}
            />
          </View>

          <If when={props.currentProjectId != null}>
            <View testID="projects-current" class="flex-row items-center gap-2">
              <Badge status="running" label="Open" />
              <Text class="text-[13px] text-muted-foreground">{currentName()}</Text>
            </View>
          </If>

          <If when={props.error != null && props.error !== ""}>
            <Panel class="min-h-[220px]">
              <EmptyState
                testID="projects-error"
                title="Daemon unreachable"
                description={props.error ?? undefined}
                action={
                  <Button
                    label="Retry"
                    variant="primary"
                    testID="projects-retry"
                    onPress={props.onRefresh}
                  />
                }
              />
            </Panel>
          </If>

          <If when={props.error == null || props.error === ""}>
            <Panel testID="projects-panel" class="overflow-hidden min-h-[220px]">
              <If when={props.projects == null && props.loading === true}>
                <EmptyState
                  testID="projects-loading-state"
                  title="Loading projects"
                  description="Asking the daemon for the project list."
                />
              </If>

              <If when={props.projects != null && props.projects.length === 0 && props.loading !== true}>
                <EmptyState
                  testID="projects-empty"
                  title="No projects yet"
                  description="Create a project from a git folder to get started."
                  action={
                    <Button
                      label="New project"
                      variant="primary"
                      testID="projects-empty-new"
                      onPress={openSheet}
                    />
                  }
                />
              </If>

              <If when={props.projects != null && props.projects.length > 0}>
                <Each of={props.projects ?? []} key={(p: Project) => p.id}>
                  {(project) => (
                    <ListItem
                      testID={`projects-row-${project().id}`}
                      title={project().name}
                      subtitle={primaryRepoPath(project())}
                      selected={isSelected(project().id)}
                      onPress={() => props.onOpen?.(project())}
                      trailing={
                        isSelected(project().id) ? (
                          <Badge status="running" label="Open" />
                        ) : undefined
                      }
                    />
                  )}
                </Each>
              </If>
            </Panel>
          </If>
        </View>
      </Scroll>

      <Dialog
        open={sheetOpen()}
        animation="fade"
        accessibilityLabel="New project"
        onOpenChange={({ open }) => {
          if (!open) {
            closeSheet();
          }
        }}
        backdropClass="bg-foreground/40"
        class="m-auto w-[560px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
      >
        <View testID="projects-create-sheet" class="gap-3 p-4">
          <Text class="text-[15px] leading-[20px] font-semibold text-foreground">New project</Text>
          <Text class="text-[13px] leading-[18px] text-muted-foreground">
            A project is a git folder. Agents work in their own worktrees and branches.
          </Text>

          <View class="gap-1.5">
            <Text class="text-[12px] font-medium text-muted-foreground">Folder</Text>
            <View class="flex-row gap-2 items-center">
              <TextInput
                testID="projects-create-path"
                value={draftPath()}
                onChange={(value) => draftPath.set(value)}
                placeholder="Choose a git folder"
                class="flex-1 min-w-0"
                accessibilityLabel="Folder path"
              />
              <Button
                label="Browse"
                testID="projects-create-browse"
                onPress={() => void browseFolder()}
                disabled={createBusy() || pickBusy()}
                busy={pickBusy()}
              />
            </View>
          </View>

          <View class="gap-1.5">
            <Text class="text-[12px] font-medium text-muted-foreground">Name</Text>
            <TextInput
              testID="projects-create-name"
              value={draftName()}
              onChange={(value) => draftName.set(value)}
              placeholder="Project name"
              accessibilityLabel="Project name"
            />
          </View>

          <If when={createError() != null && createError() !== ""}>
            <Text testID="projects-create-error" class="text-[13px] text-destructive">
              {createError()}
            </Text>
          </If>

          <View class="flex-row justify-end gap-2 pt-1">
            <Button
              label="Cancel"
              testID="projects-create-cancel"
              onPress={closeSheet}
              disabled={createBusy()}
            />
            <Button
              label="Create project"
              variant="primary"
              testID="projects-create-submit"
              onPress={() => void submitCreate()}
              disabled={createBusy() || pickBusy()}
              busy={createBusy()}
            />
          </View>
        </View>
      </Dialog>
    </View>
  );
}

function folderBaseName(path: string): string {
  const trimmed = path.replace(/[/\\]+$/, "");
  const parts = trimmed.split(/[/\\]/);
  return parts[parts.length - 1] ?? "";
}

function primaryRepoPath(project: Project): string | undefined {
  const path = project.repos[0]?.path;
  if (path == null || path === "") {
    return undefined;
  }
  return path;
}
