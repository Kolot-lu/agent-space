import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import type { Command, EnvFindingDto, SecretDto } from "../src/generated";
import { SecretsScreen } from "../src/features/secrets";
import {
  BACKEND_REPO,
  FRONTEND_REPO,
  NOW_MS,
  SHOP_AGENTS,
  SHOP_PROJECT,
  shopSecrets,
} from "../src/features/repositories/sample-fixtures";
import {
  createToolingFake,
  type FakeReply,
} from "../src/features/tooling/tooling-fake";

/** Secrets screen with a 14-secret group (collapsed) and small groups (open). */
function manySecrets(): SecretDto[] {
  const base = shopSecrets();
  const template = base[1]!;
  const extra: SecretDto[] = Array.from({ length: 14 }, (_, index) => ({
    ...template,
    id: `dddddddd-dddd-4ddd-8ddd-${String(index).padStart(12, "0")}`,
    name: `EXAMPLE_KEY_${String(index + 1).padStart(2, "0")}`,
    description: "Example value placeholder",
    scope: { kind: "repo" as const, repo: BACKEND_REPO },
    env: "staging",
    source: "backend/.env.staging",
  }));
  return [...base, ...extra];
}

function manyFindings(): EnvFindingDto[] {
  return [
    {
      repo: BACKEND_REPO,
      relative: ".env.staging",
      env: "staging",
      tracked: false,
      example: false,
      skipped_lines: 0,
      keys: Array.from({ length: 145 }, (_, index) => ({
        name: `EXAMPLE_KEY_${String(index + 1).padStart(3, "0")}`,
        valid_name: true,
        imported: false,
      })),
    },
    {
      repo: FRONTEND_REPO,
      relative: ".env.local",
      env: "dev",
      tracked: false,
      example: false,
      skipped_lines: 0,
      keys: [{ name: "EXAMPLE_PUBLIC_URL", valid_name: true, imported: false }],
    },
  ];
}

function answer(command: Command): FakeReply {
  switch (command.type) {
    case "list_secrets":
      return { type: "secrets", secrets: manySecrets() };
    case "list_secret_uses":
      return { type: "secret_uses", uses: [] };
    case "list_agents":
      return { type: "agents", agents: SHOP_AGENTS };
    case "list_changesets":
      return { type: "changesets", changesets: [] };
    case "scan_env_files":
      return { type: "env_findings", findings: manyFindings() };
    case "get_project_settings":
      return {
        type: "project_settings",
        settings: {
          roles: [],
          autonomy: null,
          rules: null,
          secrets: null,
          repos: null,
          open_changesets: null,
        },
      };
    default:
      return { type: "done" };
  }
}

function Harness() {
  const fake = createToolingFake("secrets-many", answer);
  return (
    <View class="flex-1 bg-background">
      <If when={fake.ready()}>
        <SecretsScreen
          client={fake.client}
          project={SHOP_PROJECT}
          nowMs={() => NOW_MS}
        />
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main" title="Secrets">
    <Harness />
  </Window>
));
