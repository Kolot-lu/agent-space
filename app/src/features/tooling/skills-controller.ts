import { signal } from "nsh";
import { FolderPicker } from "folder-picker";
import { errorMessage, type DaemonClient } from "../../api";
import {
  addSkill,
  listSkills,
  refreshSkill,
  removeSkill,
  setSkillRoles,
} from "../../api/tooling";
import type { ProjectId, RoleFilterDto, SkillInputDto, SkillViewDto } from "../../generated";
import {
  pendingSkillRequests,
  skillNameOf,
  skillRows,
  type PendingSkillRequest,
  type SkillTableRow,
} from "./skills-copy";
import {
  bindToolingReload,
  changeActions,
  loadSettingsAndSheets,
  loadToolingPage,
} from "./tooling-reload";

export type PickSkillFolder = (title?: string) => Promise<string | null>;

export type SkillAddKind = "folder" | "git" | null;

export type SkillsController = {
  readonly rows: () => SkillTableRow[];
  readonly roles: () => string[];
  readonly requests: () => PendingSkillRequest[];
  readonly loading: () => boolean;
  readonly error: () => string | null;
  readonly addError: () => string | null;
  readonly addKind: () => SkillAddKind;
  readonly folderPath: () => string;
  readonly global: () => boolean;
  readonly gitUrl: () => string;
  readonly gitRev: () => string;
  readonly skillName: () => string;
  readonly removeName: () => string | null;
  readonly openFolder: () => Promise<void>;
  readonly openGit: () => void;
  readonly closeAdd: () => void;
  readonly setGlobal: (value: boolean) => void;
  readonly setGitUrl: (value: string) => void;
  readonly setGitRev: (value: string) => void;
  readonly setSkillName: (value: string) => void;
  readonly submitAdd: () => Promise<void>;
  readonly refresh: (name: string) => Promise<void>;
  readonly askRemove: (name: string | null) => void;
  readonly confirmRemove: () => Promise<void>;
  readonly saveRoles: (name: string, roles: RoleFilterDto) => Promise<void>;
  readonly approve: (changesetId: string) => Promise<void>;
  readonly reject: (changesetId: string) => Promise<void>;
};

/** Loads skills and reloads on tooling or changeset events. */
export function createSkillsController(
  client: DaemonClient,
  project: ProjectId,
  pickFolder?: PickSkillFolder,
): SkillsController {
  const pick =
    pickFolder ?? ((title?: string) => FolderPicker.pickFolder(title ?? null));
  const skills = signal<SkillViewDto[]>([]);
  const roles = signal<string[]>([]);
  const requests = signal<PendingSkillRequest[]>([]);
  const loading = signal(true);
  const error = signal<string | null>(null);
  const addError = signal<string | null>(null);
  const addKind = signal<SkillAddKind>(null);
  const folderPath = signal("");
  const global = signal(false);
  const gitUrl = signal("");
  const gitRev = signal("");
  const skillName = signal("");
  const removeName = signal<string | null>(null);
  let alive = true;
  let nameEdited = false;

  const reload = async (): Promise<void> => {
    await loadToolingPage(
      () =>
        Promise.all([
          listSkills(client, project),
          loadSettingsAndSheets(client, project),
        ]),
      {
        alive: () => alive,
        error,
        loading,
        apply: ([nextSkills, [settings, sheets]]) => {
          skills.set(nextSkills);
          roles.set(settings.roles.map((role) => role.role));
          requests.set(pendingSkillRequests(sheets));
        },
      },
    );
  };

  bindToolingReload(client, project, reload, () => {
    alive = false;
  });

  return {
    rows: () => skillRows(skills()),
    roles,
    requests,
    loading,
    error,
    addError,
    addKind,
    folderPath,
    global,
    gitUrl,
    gitRev,
    skillName,
    removeName,
    openFolder: async () => {
      addError.set(null);
      const path = await pick("Skill folder");
      if (path == null || path === "") {
        return;
      }
      folderPath.set(path);
      nameEdited = false;
      skillName.set(skillNameOf(path));
      addKind.set("folder");
    },
    openGit: () => {
      addError.set(null);
      nameEdited = false;
      skillName.set(skillNameOf(gitUrl()));
      addKind.set("git");
    },
    closeAdd: () => {
      addKind.set(null);
      addError.set(null);
    },
    setGlobal: global.set,
    setGitUrl: (value) => {
      gitUrl.set(value);
      if (!nameEdited) {
        skillName.set(skillNameOf(value));
      }
    },
    setGitRev: gitRev.set,
    setSkillName: (value) => {
      nameEdited = true;
      skillName.set(value);
    },
    submitAdd: async () => {
      addError.set(null);
      const input = addInput(
        addKind(),
        folderPath(),
        gitUrl(),
        gitRev(),
        skillName(),
      );
      if (input == null) {
        addError.set("Enter a skill name and source.");
        return;
      }
      try {
        await addSkill(client, project, input, addKind() === "folder" && global());
        addKind.set(null);
        folderPath.set("");
        gitUrl.set("");
        gitRev.set("");
        skillName.set("");
        nameEdited = false;
        global.set(false);
        await reload();
      } catch (caught) {
        addError.set(errorMessage(caught));
      }
    },
    refresh: async (name) => {
      addError.set(null);
      try {
        await refreshSkill(client, project, name);
        await reload();
      } catch (caught) {
        addError.set(errorMessage(caught));
      }
    },
    askRemove: removeName.set,
    confirmRemove: async () => {
      const name = removeName();
      if (name == null) {
        return;
      }
      await removeSkill(client, project, name);
      removeName.set(null);
      await reload();
    },
    saveRoles: async (name, next) => {
      await setSkillRoles(client, project, name, next);
      await reload();
    },
    ...changeActions(client, project, reload),
  };
}

function addInput(
  kind: SkillAddKind,
  folderPath: string,
  gitUrl: string,
  gitRev: string,
  skillName: string,
): SkillInputDto | null {
  const name = skillName.trim();
  if (name === "") {
    return null;
  }
  if (kind === "folder" && folderPath !== "") {
    return {
      name,
      source: { type: "folder", path: folderPath },
      roles: { type: "all" },
    };
  }
  if (kind === "git" && gitUrl.trim() !== "") {
    const url = gitUrl.trim();
    const rev = gitRev.trim();
    return {
      name,
      source: { type: "git", url, rev: rev === "" ? null : rev },
      roles: { type: "all" },
    };
  }
  return null;
}
