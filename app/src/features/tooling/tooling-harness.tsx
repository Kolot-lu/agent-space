import type { JSX } from "nsh";
import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import type { DaemonClient } from "../../api";
import type { Project } from "../../generated";
import { ProjectSettingsShell } from "../settings/project-settings-shell";
import type { ProjectSettingsSection } from "../settings/project-settings-nav";
import type { PickSkillFolder } from "./skills-controller";

export type ToolingHarnessProps = {
  readonly ready: () => boolean;
  readonly client: DaemonClient;
  readonly project: Project;
  readonly initialSection: ProjectSettingsSection;
  readonly pickFolder?: PickSkillFolder;
  readonly onOpenSecrets?: () => void;
  readonly toolbar?: JSX.Element;
};

/** Command log strip and project settings shell for tooling harnesses. */
export function ToolingHarness(props: ToolingHarnessProps) {
  return (
    <View class="flex-1 bg-background">
      {props.toolbar}
      <If when={props.ready()}>
        <ProjectSettingsShell
          client={props.client}
          project={props.project}
          initialSection={props.initialSection}
          pickFolder={props.pickFolder}
          onOpenSecrets={props.onOpenSecrets}
        />
      </If>
    </View>
  );
}

/** Mounts a tooling harness in the main window. */
export function mountToolingWindow(render: () => JSX.Element): void {
  mount(() => (
    <Window id="main">
      {render()}
    </Window>
  ));
}
