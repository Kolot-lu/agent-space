import type { ChangesetDto, SkillViewDto } from "../../generated";
import { MCP_PROJECT, mcpModelSettings } from "./mcp-fixtures";

export const SKILLS_PROJECT = MCP_PROJECT;
export const SKILL_REQUEST_ID = "cccccccc-cccc-4ccc-8ccc-cccccccccc97";
export const SKILL_FOLDER = "/skills/planning";
export const SKILL_GIT_URL = "https://git.example/team/skills";
export const SKILL_NAME_MISMATCH = "SKILL.md name does not match the skill name";

export { mcpModelSettings as skillsModelSettings };

export function folderSkill(): SkillViewDto {
  return {
    name: "rust-conventions",
    description: "Error handling, sqlx patterns and module layout for this repo.",
    roles: { type: "roles", roles: ["backend"] },
    enabled: true,
    source: { type: "folder", path: "/skills/rust" },
    global: false,
  };
}

export function gitSkill(): SkillViewDto {
  return {
    name: "ui-review",
    description: "Accessibility and visual checks before reporting UI work.",
    roles: { type: "roles", roles: ["frontend"] },
    enabled: true,
    source: { type: "git", url: "https://git.example/team/skills", rev: "main" },
    global: false,
  };
}

export function globalSkill(): SkillViewDto {
  return {
    name: "shared-notes",
    description: "Notes shared with every project.",
    roles: { type: "all" },
    enabled: true,
    source: { type: "folder", path: "/library/shared-notes" },
    global: true,
  };
}

export function multiRoleSkill(): SkillViewDto {
  return {
    name: "test-writing",
    description: "Contract tests from OpenAPI, fixtures per test, no shared state.",
    roles: { type: "roles", roles: ["tests", "backend"] },
    enabled: true,
    source: { type: "repo", path: ".skills/test-writing" },
    global: false,
  };
}

export function listedSkills(): SkillViewDto[] {
  return [folderSkill(), gitSkill(), globalSkill(), multiRoleSkill()];
}

export function pendingSkillRequest(): ChangesetDto {
  return {
    id: SKILL_REQUEST_ID,
    project: SKILLS_PROJECT.id,
    author: {
      type: "agent",
      agent: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
    },
    reason: "give the coordinator a planning pack",
    created_at: 1_700_000_300_000,
    items: [
      {
        index: 0,
        kind: {
          type: "add_skill",
          input: {
            name: "planning",
            source: { type: "folder", path: SKILL_FOLDER },
            roles: { type: "roles", roles: ["coordinator"] },
          },
        },
        status: "pending",
        error: null,
        has_undo: false,
      },
    ],
  };
}
