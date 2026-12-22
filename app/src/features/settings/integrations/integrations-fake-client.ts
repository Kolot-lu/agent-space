import { signal, type Signal } from "nsh";
import type {
  Command,
  ForgeSettingsDto,
  ForgeViewDto,
} from "../../../generated";
import {
  createToolingFake,
  type FakeReply,
  type ToolingFake,
} from "../../tooling/tooling-fake";
import { forgeSecrets, shopView, SHOP_TASKS } from "./integrations-fixtures";

export type IntegrationsFakeOptions = {
  readonly connected?: boolean;
  readonly scopes?: string[];
  /** Fails `set_forge` calls that carry a new connection. */
  readonly rejectConnect?: string;
  readonly noSecrets?: boolean;
};

/** In-memory daemon for the Integrations screen. */
export function createIntegrationsFake(
  options: IntegrationsFakeOptions = {},
): ToolingFake {
  const view = signal<ForgeViewDto>(shopView(options.connected !== false));
  return createToolingFake("integrations-harness", (command) =>
    answer(command, view, options),
  );
}

function answer(
  command: Command,
  view: Signal<ForgeViewDto>,
  options: IntegrationsFakeOptions,
): FakeReply {
  switch (command.type) {
    case "get_forge":
      return { type: "forge", view: view() };
    case "set_forge":
      return storeSettings(command.settings, view, options);
    case "verify_forge":
      return {
        type: "forge_account",
        account: { login: "acme", scopes: options.scopes ?? ["repo", "workflow"] },
      };
    case "disconnect_forge": {
      const { connection: _gone, ...rest } = view().settings;
      view.set({ ...view(), settings: rest });
      return { type: "forge", view: view() };
    }
    case "list_tasks":
      return { type: "tasks", tasks: SHOP_TASKS };
    case "list_secrets":
      return { type: "secrets", secrets: options.noSecrets === true ? [] : forgeSecrets() };
    default:
      return { type: "done" };
  }
}

function storeSettings(
  settings: ForgeSettingsDto,
  view: Signal<ForgeViewDto>,
  options: IntegrationsFakeOptions,
): FakeReply {
  const old = view().settings.connection;
  const next = settings.connection;
  const changed = next != null && next.token !== old?.token;
  if (changed && options.rejectConnect != null) {
    return { fail: options.rejectConnect };
  }
  const connection =
    next == null ? undefined : { ...next, account: next.account ?? "acme" };
  const stored: ForgeSettingsDto = { ...settings, connection };
  if (connection == null) {
    delete stored.connection;
  }
  const repos = view().repos.map((repo) => overridden(repo, stored));
  view.set({ ...view(), settings: stored, repos });
  return { type: "forge", view: view() };
}

function overridden(
  repo: ForgeViewDto["repos"][number],
  settings: ForgeSettingsDto,
): ForgeViewDto["repos"][number] {
  const found = settings.repos.find((map) => map.repo === repo.repo);
  if (found != null) {
    return { ...repo, slug: found.slug, mapped_from: "override" };
  }
  return repo.mapped_from === "override"
    ? { ...repo, slug: "acme/from-remote", mapped_from: "remote" }
    : repo;
}
