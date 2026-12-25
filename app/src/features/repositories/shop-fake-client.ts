import { signal, type Signal } from "nsh";
import type { DaemonClient } from "../../api";
import type {
  Command,
  CommandOutput,
  Project,
  SecretDto,
  SecretUseDto,
} from "../../generated";
import { forgeView } from "../tasks/forge-pr-fixtures";
import {
  createToolingFake,
  type FakeReply,
} from "../tooling/tooling-fake";
import {
  SHOP_AGENTS,
  SHOP_PROJECT,
  SHOP_ROLES,
  shopFindings,
  shopGrant,
  shopSecrets,
  shopStatuses,
  shopUses,
} from "./sample-fixtures";
import { patchRepo, setAccess } from "./shop-fake-access";

export type ShopFake = {
  readonly client: DaemonClient;
  readonly ready: () => boolean;
  readonly commandLog: () => string;
};

export type ShopFakeOptions = {
  readonly emptyRepos?: boolean;
  readonly emptySecrets?: boolean;
  readonly loadError?: string;
  readonly addError?: string;
  readonly removeError?: string;
  readonly accessError?: string;
  readonly revealError?: string;
  readonly revealValue?: string;
  readonly grant?: boolean;
  /** Connected forge with every repository mapped: PR mode notes show. */
  readonly prMode?: boolean;
  /** A long default branch with a dirty/ahead status badge. */
  readonly longBranch?: boolean;
  readonly rotateRuns?: string[];
};

/** In-memory daemon for Repositories and Secrets screens. */
export function createShopFakeClient(options?: ShopFakeOptions): ShopFake {
  const project = signal<Project>(
    options?.emptyRepos === true
      ? { ...SHOP_PROJECT, repos: [] }
      : options?.longBranch === true
        ? {
            ...SHOP_PROJECT,
            repos: SHOP_PROJECT.repos.map((repo) =>
              repo.primary === true
                ? repo
                : { ...repo, default_branch: "feat/marketing-shots" },
            ),
          }
        : SHOP_PROJECT,
  );
  const secrets = signal<SecretDto[]>(
    options?.emptySecrets === true ? [] : shopSecrets(),
  );
  const uses = signal<SecretUseDto[]>(
    options?.emptySecrets === true ? [] : shopUses(),
  );
  let grants = options?.grant === false ? [] : [shopGrant()];
  return createToolingFake("shop-harness", (command) =>
    answer(command, {
      project,
      secrets,
      uses,
      grants: () => grants,
      setGrants: (next) => {
        grants = next;
      },
      options: options ?? {},
    }),
  );
}

type State = {
  readonly project: Signal<Project>;
  readonly secrets: Signal<SecretDto[]>;
  readonly uses: Signal<SecretUseDto[]>;
  readonly grants: () => ReturnType<typeof shopGrant>[];
  readonly setGrants: (next: ReturnType<typeof shopGrant>[]) => void;
  readonly options: ShopFakeOptions;
};

function answer(command: Command, state: State): FakeReply {
  if (state.options.loadError != null && isLoad(command.type)) {
    return { fail: state.options.loadError };
  }
  switch (command.type) {
    case "list_projects":
      return { type: "projects", projects: [state.project()] };
    case "get_project_settings":
      return {
        type: "project_settings",
        settings: {
          roles: SHOP_ROLES,
          autonomy: null,
          rules: null,
          secrets: null,
          repos: null,
          open_changesets: null,
        },
      };
    case "get_repo_status":
      return { type: "repo_statuses", statuses: shopStatuses(state.options.longBranch === true) };
    case "add_repo":
      return addRepo(state);
    case "remove_repo":
      return removeRepo(state, command.repo);
    case "set_repo_roles":
      return patchRepo(state.project, command.repo, { roles: command.roles });
    case "set_repo_access":
      return setAccess(state.project, state.options.accessError, command);
    case "set_primary_repo":
      return setPrimary(state, command.repo);
    case "set_merge_checks":
      return setChecks(state, command.repo, command.checks);
    case "list_secrets":
      return { type: "secrets", secrets: state.secrets() };
    case "list_secret_uses":
      return { type: "secret_uses", uses: filterUses(state.uses(), command) };
    case "list_agents":
      return { type: "agents", agents: SHOP_AGENTS };
    case "list_changesets":
      return { type: "changesets", changesets: state.grants() };
    case "scan_env_files":
      return { type: "env_findings", findings: shopFindings() };
    case "import_env":
      return {
        type: "env_imported",
        imported: command.items.map((item) => item.name),
        skipped_existing: [],
        deleted_source: command.delete_source,
      };
    case "reveal_secret":
      return reveal(state);
    case "rotate_secret":
      return rotate(state, command.secret);
    case "create_secret":
      return createSecret(state, command);
    case "update_secret":
      return updateSecret(state);
    case "delete_secret":
      state.secrets.set(
        state.secrets().filter((row) => row.id !== command.secret),
      );
      return { type: "done" };
    case "allow_secret_once":
    case "deny_secret_grant":
    case "approve_change":
    case "reject_change":
      state.setGrants([]);
      return command.type === "approve_change" || command.type === "reject_change"
        ? { type: "changeset", changeset: shopGrant() }
        : { type: "done" };
    case "get_forge":
      return state.options.prMode === true
        ? { type: "forge", view: forgeView([]) }
        : { type: "done" };
    case "restart_commands":
      return { type: "restarted_commands", commands: [] };
    default:
      return { type: "done" };
  }
}

function isLoad(type: Command["type"]): boolean {
  return (
    type === "list_projects" ||
    type === "list_secrets" ||
    type === "get_repo_status"
  );
}

function addRepo(state: State): FakeReply {
  if (state.options.addError != null) {
    return { fail: state.options.addError };
  }
  return { type: "project", project: state.project() };
}

function removeRepo(state: State, repo: string): FakeReply {
  if (state.options.removeError != null) {
    return { fail: state.options.removeError };
  }
  const next = {
    ...state.project(),
    repos: state.project().repos.filter((item) => item.id !== repo),
  };
  state.project.set(next);
  return { type: "project", project: next };
}

function setChecks(
  state: State,
  repo: string,
  checks: { name: string; argv: string[] }[],
): FakeReply {
  const next = {
    ...state.project(),
    repos: state.project().repos.map((item) =>
      item.id === repo ? { ...item, merge_checks: checks } : item,
    ),
  };
  state.project.set(next);
  const updated = next.repos.find((item) => item.id === repo);
  if (updated == null) {
    return { fail: "unknown repo" };
  }
  return { type: "repo", repo: updated };
}

function setPrimary(state: State, repo: string): FakeReply {
  const next = {
    ...state.project(),
    repos: state.project().repos.map((item) => ({
      ...item,
      primary: item.id === repo,
    })),
  };
  state.project.set(next);
  return { type: "project", project: next };
}

function reveal(state: State): FakeReply {
  if (state.options.revealError != null) {
    return { fail: state.options.revealError };
  }
  return {
    type: "secret_value",
    value: state.options.revealValue ?? "postgres://shop:test@localhost:5433/shop_test",
  };
}

function updateSecret(state: State): FakeReply {
  const row = state.secrets()[0] ?? shopSecrets()[0];
  if (row == null) {
    return { fail: "no secret" };
  }
  return { type: "secret", secret: row };
}

function rotate(state: State, secret: string): FakeReply {
  const row =
    state.secrets().find((item) => item.id === secret) ??
    state.secrets()[0] ??
    shopSecrets()[0];
  if (row == null) {
    return { fail: "no secret" };
  }
  return {
    type: "secret_rotated",
    secret: row,
    affected_runs: state.options.rotateRuns ?? [],
  };
}

function createSecret(
  state: State,
  command: Extract<Command, { type: "create_secret" }>,
): FakeReply {
  const created: SecretDto = {
    id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbb9",
    project: command.project,
    name: command.name,
    description: command.description,
    scope: command.scope,
    env: command.env,
    roles: { type: "all" },
    created_at: 1,
    updated_at: 1,
  };
  state.secrets.set([...state.secrets(), created]);
  return { type: "secret", secret: created };
}

function filterUses(
  uses: readonly SecretUseDto[],
  command: Extract<Command, { type: "list_secret_uses" }>,
): SecretUseDto[] {
  return uses.filter((row) => {
    if (command.secret != null && row.secret !== command.secret) {
      return false;
    }
    if (command.agent != null && row.agent !== command.agent) {
      return false;
    }
    return true;
  });
}
