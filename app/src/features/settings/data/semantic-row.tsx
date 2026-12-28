import { Text, View, cleanup } from "nsh";
import type { DaemonClient } from "../../../api";
import type { Project } from "../../../generated";
import {
  SemanticConfirmHost,
  createSemanticSearchController,
  type SemanticSearchController,
} from "../../memory";
import {
  Button,
  Panel,
  ProgressBar,
  Switch,
  formatByteSize,
  loadWhen,
} from "../../../ui";
import {
  UNAVAILABLE_HELP,
  dataRowHelp,
  dataRowLabel,
} from "../../memory/semantic-copy";

export type SemanticSearchRowProps = {
  readonly client: DaemonClient;
  readonly currentProject: Project | null;
  readonly onOpenProjectMemory?: (project: Project) => void;
  readonly controller?: SemanticSearchController;
};

/**
 * Settings › Data: device-wide semantic-search switch and project index link.
 */
export function SemanticSearchRow(props: SemanticSearchRowProps) {
  const controller =
    props.controller ??
    createSemanticSearchController({
      getClient: () => props.client,
      getProjectId: () => props.currentProject?.id ?? null,
    });

  loadWhen(
    () => props.client,
    () => controller.reload(),
  );

  cleanup(() => {
    controller.dispose();
  });

  const row = () =>
    dataRowLabel(controller.kind(), controller.downloadPercent());
  const toneClass = () => {
    if (row().tone === "done") {
      return "text-s-done";
    }
    if (row().tone === "busy") {
      return "text-accent";
    }
    return "text-muted-foreground";
  };

  return (
    <>
      <Panel testID="data-sem-row" class="px-4 py-3 gap-2">
        <View class="flex-row items-start gap-3">
          <View class="flex-1 min-w-0 gap-0.5">
            <Text
              testID="data-sem-title"
              class="text-[13px] leading-[18px] font-semibold text-foreground"
            >
              Semantic search:{" "}
              <Text class={toneClass()}>{row().label}</Text>
            </Text>
            <Text class="text-[12px] leading-[16px] text-muted-foreground">
              {controller.kind() === "unavailable"
                ? UNAVAILABLE_HELP
                : dataRowHelp(
                    controller.model()?.download_bytes ?? null,
                    formatByteSize,
                  )}
            </Text>
          </View>
          <Switch
            checked={controller.enabled() && controller.kind() !== "failed"}
            disabled={controller.busy() || controller.kind() === "unavailable"}
            accessibilityLabel="Semantic search"
            testID="data-sem-switch"
            onChange={(next) => {
              if (next) {
                controller.openConfirm();
                return;
              }
              void controller.turnOff();
            }}
          />
        </View>
        <If when={controller.kind() === "downloading"}>
          <View class="max-w-[320px]">
            <ProgressBar
              value={controller.downloadPercent()}
              thick
              testID="data-sem-bar"
              accessibilityLabel="Model download"
            />
          </View>
        </If>
        <If
          when={
            props.currentProject != null && props.onOpenProjectMemory != null
          }
        >
          <Button
            label="Open project index"
            variant="link"
            size="sm"
            testID="data-sem-index-link"
            onPress={() => {
              const project = props.currentProject;
              if (project != null) {
                props.onOpenProjectMemory?.(project);
              }
            }}
          />
        </If>
      </Panel>
      <SemanticConfirmHost controller={controller} />
    </>
  );
}
