import type {
  ForgeKindDto,
  ForgeLinkDto,
  ForgeSettingsDto,
  ForgeViewDto,
  RepoId,
  Task,
  TaskId,
} from "../../../generated";
import type { StatusKind } from "../../../ui/tokens";

/** API base the connect form starts with, per forge kind. */
export const DEFAULT_API_BASE: Record<ForgeKindDto, string> = {
  github: "https://api.github.com",
  gitlab: "https://gitlab.com/api/v4",
};

export const KIND_LABEL: Record<ForgeKindDto, string> = {
  github: "GitHub",
  gitlab: "GitLab",
};

const REQUIRED_SCOPE: Record<ForgeKindDto, string> = {
  github: "repo",
  gitlab: "api",
};

export const IMPORT_LABEL_DEFAULT = "kas";
export const MAX_RECENT_PRS = 10;

export type ToggleKey =
  | "pr_on_approve"
  | "comments_to_fix_tasks"
  | "require_ci_green"
  | "delete_branch_after_merge";

/** The scope the token lacks, or null when it is fine or the forge reports none. */
export function missingScope(
  kind: ForgeKindDto,
  scopes: readonly string[] | null,
): string | null {
  if (scopes == null || scopes.length === 0) {
    return null;
  }
  const need = REQUIRED_SCOPE[kind];
  return scopes.includes(need) ? null : need;
}

/** Settings with one switch flipped. */
export function withToggle(
  settings: ForgeSettingsDto,
  key: ToggleKey,
  value: boolean,
): ForgeSettingsDto {
  if (key === "require_ci_green" || key === "delete_branch_after_merge") {
    return { ...settings, merge: { ...settings.merge, [key]: value } };
  }
  return { ...settings, [key]: value };
}

/** Whether one switch is on. */
export function toggleValue(settings: ForgeSettingsDto, key: ToggleKey): boolean {
  if (key === "require_ci_green" || key === "delete_branch_after_merge") {
    return settings.merge[key];
  }
  return settings[key];
}

/** Settings with the import label set, or cleared when blank. */
export function withImportLabel(
  settings: ForgeSettingsDto,
  label: string | null,
): ForgeSettingsDto {
  const { import_label: _old, ...rest } = settings;
  const text = label?.trim() ?? "";
  return text === "" ? rest : { ...rest, import_label: text };
}

/** Settings with one repository's slug override set, or removed when blank. */
export function withOverride(
  settings: ForgeSettingsDto,
  repo: RepoId,
  slug: string,
): ForgeSettingsDto {
  const others = settings.repos.filter((map) => map.repo !== repo);
  const text = slug.trim();
  return {
    ...settings,
    repos: text === "" ? others : [...others, { repo, slug: text }],
  };
}

export type PrRow = {
  readonly id: string;
  readonly number: number;
  readonly title: string;
  readonly repoName: string;
  readonly url: string;
  readonly status: StatusKind;
  readonly statusText: string;
};

/** Newest pull requests first, each with its status text. */
export function prRows(view: ForgeViewDto, tasks: readonly Task[]): PrRow[] {
  const titles = new Map<TaskId, Task>(tasks.map((task) => [task.id, task]));
  const repos = new Map(view.repos.map((repo) => [repo.repo, repo.repo_name]));
  return view.links
    .filter((link) => link.kind.type === "pull_request")
    .sort((a, b) => b.synced_at - a.synced_at || b.number - a.number)
    .slice(0, MAX_RECENT_PRS)
    .map((link) => {
      const [status, statusText] = prStatus(link, fixTitle(view, link, titles));
      return {
        id: link.id,
        number: link.number,
        title: titles.get(link.task)?.title ?? `Pull request #${link.number}`,
        repoName: repos.get(link.repo) ?? "",
        url: link.url,
        status,
        statusText,
      };
    });
}

function fixTitle(
  view: ForgeViewDto,
  pr: ForgeLinkDto,
  tasks: ReadonlyMap<TaskId, Task>,
): string | null {
  for (const link of view.links) {
    const kind = link.kind;
    const fixes =
      (kind.type === "thread" || kind.type === "ci_failure") &&
      kind.pr === pr.number &&
      link.repo === pr.repo;
    const task = tasks.get(link.task);
    if (fixes && task != null && task.status.type !== "done") {
      return task.title;
    }
  }
  return null;
}

function prStatus(
  link: ForgeLinkDto,
  fix: string | null,
): [StatusKind, string] {
  if (link.blocked != null) {
    return ["waiting", `Blocked · ${link.blocked}`];
  }
  if (link.state === "merged") {
    return ["done", "Merged"];
  }
  if (link.state === "closed") {
    return ["idle", "Closed"];
  }
  switch (link.ci.type) {
    case "success":
      return ["done", "CI passing"];
    case "pending":
      return ["running", "CI running"];
    case "failure":
      return ["failed", fix == null ? "CI failed" : `CI failed · fix task ${fix}`];
    default:
      return ["idle", "No CI yet"];
  }
}

/** Replaces a link with the same id, or appends a new one. */
export function upsertLink(
  view: ForgeViewDto,
  link: ForgeLinkDto,
): ForgeViewDto {
  const known = view.links.some((item) => item.id === link.id);
  return {
    ...view,
    links: known
      ? view.links.map((item) => (item.id === link.id ? link : item))
      : [...view.links, link],
  };
}
