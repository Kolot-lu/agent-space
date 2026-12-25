import type { DaemonClient } from "../../../api";
import {
  createFirstCommit,
  createProject,
  sendToCoordinator,
  setProjectIsolation,
} from "../../../api";
import type { FolderScan, Project, ProjectId, RepoId } from "../../../generated";
import { coordinatorSetupMessage } from "./constants";
import { scanHasCommits } from "./scan-kind";

/** Injectable ports for the create sequence (real client or fakes in tests). */
export type CreateProjectApis = {
  readonly createProject: (input: {
    readonly name: string;
    readonly path: string;
    readonly description?: string;
  }) => Promise<Project>;
  readonly createFirstCommit: (id: ProjectId, repo: RepoId) => Promise<Project>;
  readonly setProjectIsolation: (
    id: ProjectId,
    isolation: "worktrees" | "in_place",
  ) => Promise<Project>;
  readonly sendToCoordinator: (id: ProjectId, text: string) => Promise<void>;
};

export type CreateSequenceInput = {
  readonly name: string;
  readonly path: string;
  readonly description: string;
  readonly scan: FolderScan;
  readonly createFirstCommitChosen: boolean;
  readonly openFeed: boolean;
};

export type CreateSequenceResult = {
  readonly project: Project;
  readonly openFeed: boolean;
  readonly followUpError?: string;
  readonly calls: readonly string[];
};

/**
 * Builds API ports from a live daemon client.
 */
export function apisFromClient(client: DaemonClient): CreateProjectApis {
  return {
    createProject: (input) => createProject(client, input),
    createFirstCommit: (id, repo) => createFirstCommit(client, id, repo),
    setProjectIsolation: (id, isolation) =>
      setProjectIsolation(client, id, isolation),
    sendToCoordinator: async (id, text) => {
      await sendToCoordinator(client, id, text);
    },
  };
}

/**
 * Creates the project, then optional first commit / worktrees / coordinator setup.
 * Create failure throws; follow-up failures return `followUpError` with the project.
 */
export async function runCreateSequence(
  apis: CreateProjectApis,
  input: CreateSequenceInput,
): Promise<CreateSequenceResult> {
  const calls: string[] = [];
  const description = input.description.trim();
  const project = await apis.createProject({
    name: input.name,
    path: input.path,
    ...(description !== "" ? { description } : {}),
  });
  calls.push("createProject");

  let current = project;
  let followUpError: string | undefined;

  if (input.createFirstCommitChosen) {
    const repoId = unbornRepoId(input.scan, current);
    if (repoId == null) {
      followUpError = "Could not find the empty repository to commit.";
      return { project: current, openFeed: input.openFeed, followUpError, calls };
    }
    try {
      current = await apis.createFirstCommit(current.id, repoId);
      calls.push("createFirstCommit");
    } catch (err) {
      return {
        project: current,
        openFeed: input.openFeed,
        followUpError: errorText(err),
        calls,
      };
    }
  }

  const wantWorktrees =
    scanHasCommits(input.scan) || input.createFirstCommitChosen;
  if (wantWorktrees) {
    try {
      current = await apis.setProjectIsolation(current.id, "worktrees");
      calls.push("setProjectIsolation");
    } catch (err) {
      return {
        project: current,
        openFeed: input.openFeed,
        followUpError: errorText(err),
        calls,
      };
    }
  }

  if (input.openFeed) {
    try {
      const setup = coordinatorSetupMessage(
        current.coordinator_can_edit_identity,
      );
      await apis.sendToCoordinator(current.id, setup);
      calls.push("sendToCoordinator");
    } catch (err) {
      return {
        project: current,
        openFeed: input.openFeed,
        followUpError: errorText(err),
        calls,
      };
    }
  }

  return { project: current, openFeed: input.openFeed, followUpError, calls };
}

function unbornRepoId(scan: FolderScan, project: Project): RepoId | null {
  const unborn = scan.repos.find((repo) => !repo.has_commits);
  if (unborn == null) {
    return primaryRepoId(project);
  }
  const match = project.repos.find((repo) => repo.path === unborn.path);
  return match?.id ?? primaryRepoId(project);
}

function primaryRepoId(project: Project): RepoId | null {
  const flagged = project.repos.find((repo) => repo.primary === true);
  return (flagged ?? project.repos.find(() => true))?.id ?? null;
}

function errorText(err: unknown): string {
  if (err instanceof Error && err.message !== "") {
    return err.message;
  }
  return String(err);
}
