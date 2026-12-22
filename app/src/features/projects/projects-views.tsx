import { Text, View } from "nsh";
import { Tooltip } from "nsh/base";
import type { Project } from "../../generated";
import { Panel } from "../../ui";
import { isolationLabel } from "./isolation-label";
import { ProjectDeviceChip, ProjectNameBadge, ProjectPathText } from "./project-identity-text";
import { ProjectPressable } from "./project-pressable";
import {
  projectItemProps,
  type ProjectItemProps,
  type ProjectsViewProps,
} from "./project-view-props";
import { ResolvedProjectIcon } from "./resolved-project-icon";

export type ProjectsTableProps = ProjectsViewProps;
export type ProjectsGridProps = ProjectsViewProps;

/**
 * Projects list as a dense table (design List view).
 */
export function ProjectsTable(props: ProjectsTableProps) {
  return (
    <View testID="projects-table" class="w-full">
      <View class="flex-row items-center px-3.5 py-2 border-b border-border gap-3">
        <Text class="flex-[3] text-[11px] leading-[14px] font-semibold uppercase tracking-wide text-muted-foreground">
          Project
        </Text>
        <Text class="w-[72px] text-[11px] leading-[14px] font-semibold uppercase tracking-wide text-muted-foreground">
          Repos
        </Text>
        <Text class="w-[88px] text-[11px] leading-[14px] font-semibold uppercase tracking-wide text-muted-foreground">
          Isolation
        </Text>
      </View>
      <Each of={props.projects} key={(p: Project) => p.id}>
        {(project) => <ProjectTableRow {...projectItemProps(props, project())} />}
      </Each>
    </View>
  );
}

/**
 * Projects as cards (design Grid view: auto-fill ≥280 px, gap 12).
 */
export function ProjectsGrid(props: ProjectsGridProps) {
  return (
    <View
      testID="projects-grid"
      class="p-3.5"
      style={{
        display: "grid",
        gridTemplateColumns: "repeat(auto-fill, minmax(280px, 1fr))",
        gap: 12,
      }}
    >
      <Each of={props.projects} key={(p: Project) => p.id}>
        {(project) => <ProjectGridCard {...projectItemProps(props, project())} />}
      </Each>
    </View>
  );
}

function ProjectTableRow(props: ProjectItemProps) {
  const description = props.project.description ?? "";
  return (
    <ProjectPressable
      testID={`projects-row-${props.project.id}`}
      project={props.project}
      onOpen={props.onOpen}
      class="w-full hover:bg-surface-2 active:bg-surface-3"
    >
      <View
        class={[
          "flex-row items-start gap-3 px-3.5 py-2.5 border-b border-border",
          props.selected ? "bg-accent-soft" : "",
        ].join(" ")}
      >
        <View class="flex-[3] flex-row items-start gap-2.5 min-w-0">
          <ResolvedProjectIcon
            project={props.project}
            size={28}
            iconCache={props.iconCache}
            imageData={props.imageData}
            testID={`projects-icon-${props.project.id}`}
          />
          <View class="flex-1 min-w-0 gap-0.5">
            <ProjectNameBadge
              project={props.project}
              selected={props.selected}
              testID={`projects-name-${props.project.id}`}
              class="text-[13px] leading-[18px] font-semibold text-foreground truncate"
            />
            <If when={description !== ""}>
              <Text
                testID={`projects-desc-${props.project.id}`}
                class="text-[12px] leading-[16px] text-muted-foreground"
                style={{ numberOfLines: 1 }}
                tooltip={
                  <Tooltip
                    placement="bottom"
                    class="rounded-(--radius-sm) bg-popover px-2 py-1 border border-border shadow-sm max-w-[320px]"
                  >
                    <Text class="text-[12px] text-popover-foreground">{description}</Text>
                  </Tooltip>
                }
              >
                {description}
              </Text>
            </If>
            <ProjectPathText root={props.project.root} device={props.device} />
          </View>
          <ProjectDeviceChip device={props.device} testID={`projects-device-${props.project.id}`} />
        </View>
        <Text class="w-[72px] text-[13px] leading-[18px] text-foreground tabular-nums pt-1">
          {String(props.project.repos.length)}
        </Text>
        <Text class="w-[88px] text-[13px] leading-[18px] text-muted-foreground pt-1">
          {isolationLabel(props.project.isolation)}
        </Text>
      </View>
    </ProjectPressable>
  );
}

function ProjectGridCard(props: ProjectItemProps) {
  const description = props.project.description ?? "";
  return (
    <ProjectPressable
      testID={`projects-grid-card-${props.project.id}`}
      project={props.project}
      onOpen={props.onOpen}
      class="w-full min-w-0 rounded-(--radius-panel)"
    >
      <Panel
        class={[
          "w-full min-w-0 gap-2.5 p-3.5",
          props.selected ? "border-accent bg-accent-soft" : "",
        ].join(" ")}
      >
        <View class="flex-row items-start gap-2.5">
          <ResolvedProjectIcon
            project={props.project}
            size={40}
            iconCache={props.iconCache}
            imageData={props.imageData}
            testID={`projects-grid-icon-${props.project.id}`}
          />
          <View class="flex-1 min-w-0 gap-0.5">
            <ProjectNameBadge
              project={props.project}
              selected={props.selected}
              testID={`projects-grid-name-${props.project.id}`}
              class="flex-1 min-w-0 text-[15px] leading-[20px] font-semibold text-foreground truncate"
            />
            <ProjectPathText root={props.project.root} device={props.device} />
          </View>
          <ProjectDeviceChip device={props.device} testID={`projects-grid-device-${props.project.id}`} />
        </View>
        <Text
          testID={`projects-grid-desc-${props.project.id}`}
          class="text-[12px] leading-[16px] text-muted-foreground min-h-[32px]"
          style={{ numberOfLines: 2 }}
        >
          {description === "" ? " " : description}
        </Text>
      </Panel>
    </ProjectPressable>
  );
}
