import { cleanup, effect, signal, View } from "nsh";
import type { DaemonClient, ProjectIconCache } from "../../api";
import type { Project } from "../../generated";
import { AutonomySettings } from "../autonomy";
import { bindPendingChanges, ChangeHistoryScreen } from "../changesets";
import { RepositoriesScreen } from "../repositories";
import { bindSecretRequests, SecretsScreen } from "../secrets";
import { StorageSettings } from "../storage";
import { McpServersScreen, SkillsScreen } from "../tooling";
import { IntegrationsScreen } from "./integrations";
import { ProjectAgentsSettings } from "./project-agents-settings";
import {
  defaultPickProjectIcon,
  ProjectGeneralSettings,
  type PickProjectIconFn,
} from "./project-general";
import {
  ProjectSettingsNav,
  type ProjectSettingsSection,
} from "./project-settings-nav";

export type ProjectSettingsShellProps = {
  readonly client: DaemonClient;
  readonly project: Project;
  readonly iconCache?: ProjectIconCache;
  readonly onSetupProvider?: () => void;
  readonly isReady?: (provider: string) => boolean;
  /** Injected for tests; defaults to the native PNG/JPG dialog. */
  readonly pickImage?: PickProjectIconFn;
  /** Initial section. Defaults to General. */
  readonly initialSection?: ProjectSettingsSection;
  /** After removing the project from Kolot Agent Space. */
  readonly onProjectRemoved?: () => void;
  /** Injected clock for Storage screenshots and tests. */
  readonly nowMs?: () => number;
  /** Opens the project Secrets screen from MCP rows that need a secret. */
  readonly onOpenSecrets?: () => void;
  /** Injected for tests; defaults to the native folder dialog. */
  readonly pickFolder?: (title?: string) => Promise<string | null>;
};

/**
 * Project settings: left nav and the active page.
 */
export function ProjectSettingsShell(props: ProjectSettingsShellProps) {
  const section = signal<ProjectSettingsSection>(
    props.initialSection ?? "general",
  );
  const pendingCount = signal(0);
  const secretRequestCount = signal(0);
  const pickImage: PickProjectIconFn =
    props.pickImage ?? defaultPickProjectIcon;
  let appliedInitial = props.initialSection;
  let boundClient = props.client;
  let boundProject = props.project.id;
  let stopPending = bindPendingChanges(boundClient, boundProject, (next) => {
    pendingCount.set(next.count);
  });
  let stopSecrets = bindSecretRequests(boundClient, boundProject, (next) => {
    secretRequestCount.set(next.count);
  });
  cleanup(() => {
    stopPending();
    stopSecrets();
  });

  effect(() => {
    const next = props.initialSection;
    if (next != null && next !== appliedInitial) {
      appliedInitial = next;
      section.set(next);
    }
    if (next == null) {
      appliedInitial = undefined;
    }
  });

  effect(() => {
    const client = props.client;
    const projectId = props.project.id;
    if (client === boundClient && projectId === boundProject) {
      return;
    }
    boundClient = client;
    boundProject = projectId;
    // Rebind after this run: the bindings report their counts straight away.
    queueMicrotask(() => {
      stopPending();
      stopSecrets();
      pendingCount.set(0);
      secretRequestCount.set(0);
      stopPending = bindPendingChanges(client, projectId, (next) => {
        pendingCount.set(next.count);
      });
      stopSecrets = bindSecretRequests(client, projectId, (next) => {
        secretRequestCount.set(next.count);
      });
    });
  });

  return (
    <View testID="project-settings-shell" class="flex-1 flex-row min-w-0 bg-background">
      <ProjectSettingsNav
        section={section()}
        projectName={props.project.name}
        pendingCount={pendingCount()}
        secretRequestCount={secretRequestCount()}
        onSelect={section.set}
      />
      <View class="flex-1 min-w-0">
        <If when={section() === "general"}>
          <ProjectGeneralSettings
            client={props.client}
            project={props.project}
            iconCache={props.iconCache}
            pickImage={pickImage}
            onRemoved={props.onProjectRemoved}
          />
        </If>
        <If when={section() === "agents"}>
          <AgentsBranch
            client={props.client}
            project={props.project}
            onSetupProvider={props.onSetupProvider}
            isReady={props.isReady}
          />
        </If>
        <If when={section() === "repositories"}>
          <RepositoriesScreen
            client={props.client}
            project={props.project}
            pickFolder={props.pickFolder}
          />
        </If>
        <If when={section() === "mcp"}>
          <McpServersScreen
            client={props.client}
            project={props.project}
            onOpenSecrets={() => {
              section.set("secrets");
              props.onOpenSecrets?.();
            }}
          />
        </If>
        <If when={section() === "skills"}>
          <SkillsScreen
            client={props.client}
            project={props.project}
            pickFolder={props.pickFolder}
          />
        </If>
        <If when={section() === "storage"}>
          <StorageSettings
            client={props.client}
            project={props.project}
            nowMs={props.nowMs}
          />
        </If>
        <If when={section() === "secrets"}>
          <SecretsScreen
            client={props.client}
            project={props.project}
            nowMs={props.nowMs}
          />
        </If>
        <If when={section() === "integrations"}>
          <IntegrationsScreen
            client={props.client}
            project={props.project}
            onOpenSecrets={() => section.set("secrets")}
          />
        </If>
        <If when={section() === "autonomy"}>
          <AutonomySettings client={props.client} project={props.project} />
        </If>
        <If when={section() === "history"}>
          <ChangeHistoryScreen
            client={props.client}
            project={props.project}
            nowMs={props.nowMs}
          />
        </If>
      </View>
    </View>
  );
}

/**
 * Mounts Agents with a project snapshot so load effects are not re-fired by
 * parent prop churn (e.g. harness command-log updates).
 */
function AgentsBranch(props: {
  readonly client: DaemonClient;
  readonly project: Project;
  readonly onSetupProvider?: () => void;
  readonly isReady?: (provider: string) => boolean;
}) {
  const project = props.project;
  return (
    <ProjectAgentsSettings
      client={props.client}
      project={project}
      onSetupProvider={props.onSetupProvider}
      isReady={props.isReady}
    />
  );
}
