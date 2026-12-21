import type { ChangesetDto, RoleFilterDto, SkillSourceDto, SkillViewDto } from "../../generated";
import { pendingAddRequests } from "./mcp-copy";

export type SkillTableRow = {
  readonly name: string;
  readonly description: string;
  readonly source: SkillSourceDto;
  readonly roles: RoleFilterDto;
  readonly global: boolean;
};

export type PendingSkillRequest = {
  readonly changesetId: string;
  readonly name: string;
  readonly roles: string;
  readonly reason: string;
};

/** Listed skills as table rows. */
export function skillRows(skills: readonly SkillViewDto[]): SkillTableRow[] {
  return skills.map((skill) => ({
    name: skill.name,
    description: skill.description,
    source: skill.source,
    roles: skill.roles,
    global: skill.global,
  }));
}

/** Chip label for a skill source. */
export function sourceLabel(source: SkillSourceDto): string {
  if (source.type === "folder") {
    return pathTail(source.path);
  }
  if (source.type === "git") {
    return `git · ${repoTail(source.url)}`;
  }
  return source.path;
}

/** Icon for a skill source chip. */
export function sourceIcon(source: SkillSourceDto): "folder" | "branch" {
  return source.type === "git" ? "branch" : "folder";
}

/** Skill name taken from a folder path or a git URL. */
export function skillNameOf(pathOrUrl: string): string {
  const trimmed = pathOrUrl.replace(/[\\/]+$/, "");
  const tail = trimmed.split(/[\\/]/).pop() ?? "";
  return tail.replace(/\.git$/i, "").toLowerCase();
}

/** Pending coordinator AddSkill items. */
export function pendingSkillRequests(
  sheets: readonly ChangesetDto[],
): PendingSkillRequest[] {
  return pendingAddRequests(sheets, "add_skill");
}

function pathTail(path: string): string {
  const trimmed = path.replace(/[\\/]+$/, "");
  return trimmed.split(/[\\/]/).pop() ?? path;
}

function repoTail(url: string): string {
  const clean = url.replace(/\.git$/i, "").replace(/\/+$/, "");
  const parts = clean.split(/[/:]/).filter((part) => part !== "");
  return parts.slice(-2).join("/") || clean;
}
