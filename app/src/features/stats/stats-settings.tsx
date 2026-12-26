import { Scroll, Text, View, cleanup, effect } from "nsh";
import type { DaemonClient } from "../../api";
import type { ModelHintDto, Project, StatsWindowDto } from "../../generated";
import {
  Banner,
  LoadingIndicator,
  SegmentedControl,
  SelectField,
  loadWhen,
} from "../../ui";
import { createStatsController } from "./stats-controller";
import {
  ALL_PROJECTS,
  STATS_FOOTNOTE,
  STATS_SUBTITLE,
  STATS_TITLE,
  STATS_WINDOW_OPTIONS,
  unattributedFootnote,
} from "./stats-copy";
import { StatsHintList } from "./stats-hint";
import { StatsTable } from "./stats-table";

export type StatsSettingsProps = {
  readonly client: DaemonClient;
  readonly projects?: readonly Project[] | null;
};

/** Settings › Model stats. */
export function StatsSettings(props: StatsSettingsProps) {
  const controller = createStatsController(
    () => props.client,
    () => props.projects,
  );

  effect(() => {
    controller.attach();
    cleanup(() => controller.detach());
  });

  loadWhen(
    () => ({
      client: props.client,
      window: controller.window(),
      project: controller.projectId(),
    }),
    () => controller.reload(),
  );

  const stats = () => controller.stats();
  const footnote = () => unattributedFootnote(stats()?.unattributed ?? 0);

  return (
    <View testID="stats-settings" class="flex-1 min-w-0 bg-background">
      <Scroll class="flex-1" contentClass="px-6 py-5">
        <View class="w-full max-w-[1040px] gap-4">
          <StatsHeader
            window={controller.window()}
            projectId={controller.projectId()}
            projects={controller.projects()}
            onWindow={(next) => controller.setWindow(next)}
            onProject={(next) => controller.setProject(next)}
          />
          <If when={controller.loading() && stats() == null}>
            <LoadingIndicator testID="stats-loading" label="Loading model stats…" />
          </If>
          <If when={controller.error()}>
            {(message) => (
              <Banner tone="fail" testID="stats-error">
                <Text class="text-[13px] text-foreground">{message()}</Text>
              </Banner>
            )}
          </If>
          <If when={controller.visibleHints().length > 0}>
            <StatsHintList
              hints={controller.visibleHints()}
              providers={controller.providers()}
              busyRole={controller.applying()}
              onUse={(hint: ModelHintDto) => {
                void controller.applyHint(hint);
              }}
            />
          </If>
          <If when={stats() != null}>
            <StatsTable
              rows={controller.visibleRows()}
              providers={controller.providers()}
              sort={controller.sort()}
              onSort={(key) => controller.toggleSort(key)}
            />
          </If>
          <If when={stats() != null && (stats()?.rows.length ?? 0) > 0}>
            <Text class="text-[12px] leading-[16px] text-muted-foreground">
              {STATS_FOOTNOTE}
            </Text>
          </If>
          <If when={footnote() !== ""}>
            <Text
              testID="stats-unattributed"
              class="text-[12px] leading-[16px] text-muted-foreground"
            >
              {footnote()}
            </Text>
          </If>
        </View>
      </Scroll>
    </View>
  );
}

function StatsHeader(props: {
  readonly window: StatsWindowDto;
  readonly projectId: string;
  readonly projects: readonly Project[];
  readonly onWindow: (window: StatsWindowDto) => void;
  readonly onProject: (projectId: string) => void;
}) {
  const options = () => [
    { value: ALL_PROJECTS, label: "All projects" },
    ...props.projects.map((project) => ({
      value: project.id,
      label: project.name,
    })),
  ];
  return (
    <View class="flex-row items-start gap-2.5 flex-wrap">
      <View class="flex-1 min-w-[260px] gap-1">
        <Text
          testID="stats-title"
          class="text-[20px] leading-[26px] font-semibold text-foreground"
        >
          {STATS_TITLE}
        </Text>
        <Text class="text-[13px] leading-[18px] text-muted-foreground">
          {STATS_SUBTITLE}
        </Text>
      </View>
      <View class="w-[200px] shrink-0">
        <SelectField
          testID="stats-project"
          label="Project"
          value={props.projectId}
          options={options()}
          onChange={props.onProject}
        />
      </View>
      <SegmentedControl
        testID="stats-window"
        accessibilityLabel="Period"
        options={[...STATS_WINDOW_OPTIONS]}
        value={props.window}
        onChange={props.onWindow}
      />
    </View>
  );
}
