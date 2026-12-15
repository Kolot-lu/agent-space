import { signal, View } from "nsh";
import type { DaemonClient, ProjectIconCache } from "../../api";
import type { Project } from "../../generated";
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
};

/**
 * Project settings: left nav (General · Agents & roles) and the active page.
 */
export function ProjectSettingsShell(props: ProjectSettingsShellProps) {
  const section = signal<ProjectSettingsSection>(
    props.initialSection ?? "general",
  );
  const pickImage: PickProjectIconFn =
    props.pickImage ?? defaultPickProjectIcon;

  return (
    <View testID="project-settings-shell" class="flex-1 flex-row min-w-0 bg-background">
      <ProjectSettingsNav
        section={section()}
        projectName={props.project.name}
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
