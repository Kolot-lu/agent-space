import { batch, signal } from "nsh";
import {
  deleteBudget,
  errorMessage,
  getModelSettings,
  listAccountUsage,
  refreshAccountUsage,
  listProjects,
  listProviders,
  listTasks,
  saveBudget,
  type DaemonClient,
} from "../../api";
import type {
  AccountUsageDto,
  BudgetInputDto,
  BudgetPeriodDto,
  BudgetScopeDto,
  BudgetStatusDto,
  Project,
  ProjectId,
  ProviderInfo,
  Task,
  UsageGroupDto,
  UsageWindowDto,
} from "../../generated";
import { createUsageSession } from "../../shell/usage-session";
import { parseMaxTokens } from "./usage-copy";

export type BudgetDraft = {
  readonly id: string | null;
  readonly kind: BudgetScopeDto["kind"];
  readonly projectId: string;
  readonly role: string;
  readonly taskId: string;
  readonly period: BudgetPeriodDto;
  readonly maxTokens: string;
};

const EMPTY_DRAFT: BudgetDraft = {
  id: null,
  kind: "all_projects",
  projectId: "",
  role: "",
  taskId: "",
  period: "month",
  maxTokens: "",
};

/** Page state: session loads, pickers, editor and delete confirm. */
export function createUsageController(getClient: () => DaemonClient | null) {
  const session = createUsageSession();
  const accountUsage = signal<AccountUsageDto[]>([]);
  const providers = signal<ProviderInfo[]>([]);
  const projects = signal<Project[]>([]);
  const tasks = signal<Task[]>([]);
  const roles = signal<string[]>([]);
  const editorOpen = signal(false);
  const draft = signal<BudgetDraft>(EMPTY_DRAFT);
  const maxError = signal<string | null>(null);
  const saveError = signal<string | null>(null);
  const deleteId = signal<string | null>(null);
  const loading = signal(false);

  async function loadPickers(client: DaemonClient): Promise<void> {
    const [usage, catalog, listed] = await Promise.all([
      listAccountUsage(client),
      listProviders(client),
      listProjects(client),
    ]);
    accountUsage.set(usage);
    providers.set(catalog);
    projects.set(listed);
    const allTasks: Task[] = [];
    for (const project of listed) {
      allTasks.push(...(await listTasks(client, project.id)));
    }
    tasks.set(allTasks);
  }

  async function loadRoles(projectId: string): Promise<void> {
    const client = getClient();
    if (client == null || projectId === "") {
      roles.set([]);
      return;
    }
    const settings = await getModelSettings(client, projectId as ProjectId);
    roles.set(settings.roles.map((row) => row.role));
  }

  async function reload(): Promise<void> {
    const client = getClient();
    if (client == null) {
      return;
    }
    loading.set(true);
    // Fire and forget: the daemon reads providers in the background and pushes the result.
    void refreshAccountUsage(client).catch(() => undefined);
    try {
      await session.load(client);
      await loadPickers(client);
    } catch (err) {
      session.error.set(errorMessage(err));
    } finally {
      loading.set(false);
    }
  }

  async function setGroup(group: UsageGroupDto): Promise<void> {
    await session.setQuery({ ...session.query(), group });
  }

  async function setWindow(window: UsageWindowDto): Promise<void> {
    await session.setQuery({ ...session.query(), window });
  }

  function openCreate(): void {
    batch(() => {
      draft.set(EMPTY_DRAFT);
      maxError.set(null);
      saveError.set(null);
      editorOpen.set(true);
    });
  }

  function openEdit(status: BudgetStatusDto): void {
    const scope = status.budget.scope;
    batch(() => {
      draft.set({
        id: status.budget.id,
        kind: scope.kind,
        projectId:
          scope.kind === "project" || scope.kind === "role" ? scope.project : "",
        role: scope.kind === "role" ? scope.role : "",
        taskId: scope.kind === "task" ? scope.task : "",
        period: status.budget.period,
        maxTokens: String(status.budget.max_tokens),
      });
      maxError.set(null);
      saveError.set(null);
      editorOpen.set(true);
    });
    if (scope.kind === "role") {
      void loadRoles(scope.project);
    }
  }

  function patchDraft(partial: Partial<BudgetDraft>): void {
    draft.set({ ...draft(), ...partial });
    maxError.set(null);
    saveError.set(null);
    if (partial.projectId != null) {
      void loadRoles(partial.projectId);
    }
  }

  function closeEditor(): void {
    editorOpen.set(false);
  }

  async function submitEditor(): Promise<void> {
    const client = getClient();
    const current = draft();
    const max = parseMaxTokens(current.maxTokens);
    if (max == null) {
      maxError.set("must be greater than 0");
      return;
    }
    const input = draftToInput(current, max);
    if (client == null || input == null) {
      return;
    }
    try {
      await saveBudget(client, input);
      editorOpen.set(false);
      await session.refresh();
    } catch (err) {
      saveError.set(errorMessage(err));
    }
  }

  async function confirmDelete(): Promise<void> {
    const client = getClient();
    const id = deleteId();
    if (client == null || id == null) {
      return;
    }
    await deleteBudget(client, id);
    deleteId.set(null);
    await session.refresh();
  }

  return {
    session,
    accountUsage,
    providers,
    projects,
    tasks,
    roles,
    editorOpen,
    draft,
    maxError,
    saveError,
    deleteId,
    loading,
    reload,
    setGroup,
    setWindow,
    openCreate,
    openEdit,
    patchDraft,
    closeEditor,
    submitEditor,
    confirmDelete,
  };
}

export type UsageController = ReturnType<typeof createUsageController>;

function draftToInput(draft: BudgetDraft, max: number): BudgetInputDto | null {
  const scope = draftScope(draft);
  if (scope == null) {
    return null;
  }
  return {
    ...(draft.id != null ? { id: draft.id } : {}),
    scope,
    period: draft.period,
    max_tokens: max,
  };
}

function draftScope(draft: BudgetDraft): BudgetScopeDto | null {
  if (draft.kind === "all_projects") {
    return { kind: "all_projects" };
  }
  if (draft.kind === "project" && draft.projectId !== "") {
    return { kind: "project", project: draft.projectId };
  }
  if (draft.kind === "role" && draft.projectId !== "" && draft.role !== "") {
    return { kind: "role", project: draft.projectId, role: draft.role };
  }
  if (draft.kind === "task" && draft.taskId !== "") {
    return { kind: "task", task: draft.taskId };
  }
  return null;
}
