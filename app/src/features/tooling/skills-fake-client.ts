import { signal } from "nsh";
import type { DaemonClient } from "../../api";
import type { ChangesetDto, SkillInputDto, SkillViewDto } from "../../generated";
import {
  SKILL_NAME_MISMATCH,
  listedSkills,
  pendingSkillRequest,
  skillsModelSettings,
} from "./skills-fixtures";
import { createToolingFake, settleChange, type FakeReply } from "./tooling-fake";

export type SkillsFake = {
  readonly client: DaemonClient;
  readonly ready: () => boolean;
  readonly commandLog: () => string;
};

export type SkillsFakeOptions = {
  readonly empty?: boolean;
  readonly pending?: boolean;
  readonly failGit?: boolean;
};

/** In-memory skills settings daemon for tests and screenshots. */
export function createSkillsFakeClient(options?: SkillsFakeOptions): SkillsFake {
  const skills = signal<SkillViewDto[]>(
    options?.empty === true ? [] : listedSkills(),
  );
  let pending: ChangesetDto[] =
    options?.pending === false ? [] : [pendingSkillRequest()];
  const failGit = options?.failGit === true;
  return createToolingFake("skills-harness", (command) => {
    switch (command.type) {
      case "list_skills":
        return { type: "skills", skills: skills() };
      case "get_model_settings":
        return { type: "model_settings", settings: skillsModelSettings() };
      case "list_changesets":
        return { type: "changesets", changesets: pending };
      case "add_skill":
        return addSkill(command.input, command.global);
      case "refresh_skill":
        return named(command.name);
      case "set_skill_roles":
        return patch(command.name, { roles: command.roles });
      case "remove_skill":
        skills.set(skills().filter((row) => row.name !== command.name));
        return { type: "done" };
      case "approve_change":
      case "reject_change": {
        const settled = settleChange(pending, command.id, pendingSkillRequest());
        pending = settled.next;
        return settled.output;
      }
      default:
        return { type: "done" };
    }
  });

  function addSkill(input: SkillInputDto, global: boolean): FakeReply {
    if (failGit && input.source.type === "git") {
      return { fail: SKILL_NAME_MISMATCH };
    }
    const skill: SkillViewDto = {
      name: input.name,
      description: "Imported skill",
      roles: input.roles,
      enabled: true,
      source: input.source,
      global,
    };
    skills.set([...skills(), skill]);
    return { type: "skill", skill };
  }

  function named(name: string): FakeReply {
    const skill = skills().find((row) => row.name === name) ?? skills()[0]!;
    return { type: "skill", skill };
  }

  function patch(name: string, next: Partial<SkillViewDto>): FakeReply {
    let found = skills()[0]!;
    skills.set(
      skills().map((row) => {
        if (row.name !== name) {
          return row;
        }
        found = { ...row, ...next };
        return found;
      }),
    );
    return { type: "skill", skill: found };
  }
}
