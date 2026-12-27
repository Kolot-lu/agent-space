import { Text, View } from "nsh";
import { Badge, Button, Icon, Panel, ProgressBar, formatByteSize } from "../../ui";
import type { SemanticSearchController } from "./controller";
import { formatCount, formatRelativeTime } from "./format";
import { semanticCardCopy } from "./semantic-copy";
import type { SemanticCardKind } from "./semantic-state";

export type SemanticCardProps = {
  readonly controller: SemanticSearchController;
  readonly projectName: string;
};

/**
 * Semantic-search card: off, downloading, indexing, waiting, paused, ready, failed.
 */
export function SemanticCard(props: SemanticCardProps) {
  const controller = props.controller;
  const copy = () => {
    const status = controller.memory();
    const last =
      status?.last_indexed_at != null
        ? formatRelativeTime(status.last_indexed_at, controller.nowMs())
        : null;
    const embedder = controller.embedder();
    const fail = embedder.state === "failed" ? embedder.reason : null;
    return semanticCardCopy({
      kind: controller.kind(),
      projectName: props.projectName,
      chunks: controller.vectors().total,
      lastIndexed: last,
      failReason: fail ?? null,
      modelBytes: controller.model()?.download_bytes ?? null,
      formatSize: formatByteSize,
      formatCount,
    });
  };
  const body = () => {
    if (controller.kind() === "paused") {
      return controller.pauseCopy() ?? copy().text;
    }
    return copy().text;
  };
  const failed = () => controller.kind() === "failed";
  return (
    <Panel
      testID="memory-sem-card"
      class={[
        "px-3.5 py-3 gap-2",
        failed() ? "border-s-fail bg-s-fail-bg" : "",
      ].join(" ")}
    >
      <View class="flex-row items-start gap-2.5 flex-wrap">
        <View class="mt-0.5">
          <Icon
            name={copy().icon}
            size={16}
            color={copy().iconColor}
            decorative
          />
        </View>
        <View class="flex-1 min-w-[240px] gap-0.5">
          <Text
            testID="memory-sem-title"
            class="text-[13px] leading-[18px] font-semibold text-foreground"
          >
            {copy().title}
          </Text>
          <Text
            testID="memory-sem-text"
            class="text-[12px] leading-[16px] text-muted-foreground"
          >
            {body()}
          </Text>
        </View>
        <CardActions controller={controller} />
      </View>
      <If when={hasProgress(controller.kind())}>
        <ProgressRow controller={controller} />
      </If>
      <If when={controller.kind() === "off" && controller.keptNote()}>
        <Text
          testID="memory-sem-kept"
          class="pl-[26px] text-[12px] leading-[16px] text-fg-3"
        >
          {keptCopy(controller)}
        </Text>
      </If>
      <If when={controller.actionError() != null}>
        <Text testID="memory-sem-error" class="text-[12px] text-destructive">
          {controller.actionError() ?? ""}
        </Text>
      </If>
    </Panel>
  );
}

function CardActions(props: { readonly controller: SemanticSearchController }) {
  const kind = () => props.controller.kind();
  return (
    <View class="flex-row items-center gap-1.5">
      <If when={kind() === "off"}>
        <Button
          label="Turn on…"
          variant="primary"
          size="sm"
          testID="memory-sem-turn-on"
          onPress={() => props.controller.openConfirm()}
        />
      </If>
      <If when={kind() === "downloading" || kind() === "ready"}>
        <Button
          label={kind() === "downloading" ? "Cancel" : "Turn off"}
          size="sm"
          testID={kind() === "downloading" ? "memory-sem-cancel" : "memory-sem-turn-off"}
          disabled={props.controller.busy()}
          onPress={() => {
            void props.controller.turnOff();
          }}
        />
      </If>
      <If when={kind() === "failed"}>
        <Button
          label="Retry"
          variant="primary"
          size="sm"
          icon="refresh"
          testID="memory-sem-retry"
          disabled={props.controller.busy()}
          onPress={() => {
            void props.controller.turnOn();
          }}
        />
      </If>
    </View>
  );
}

function hasProgress(kind: SemanticCardKind): boolean {
  return kind === "downloading" || kind === "indexing" || kind === "waiting" || kind === "paused";
}

function ProgressRow(props: { readonly controller: SemanticSearchController }) {
  const downloading = () => props.controller.kind() === "downloading";
  const percent = () => {
    if (downloading()) {
      return props.controller.downloadPercent();
    }
    const coverage = props.controller.vectors();
    if (coverage.total <= 0) {
      return 0;
    }
    return Math.round((coverage.embedded / coverage.total) * 100);
  };
  const label = () => {
    if (downloading()) {
      const bytes = props.controller.downloadBytes();
      if (bytes.total <= 0) {
        return formatByteSize(bytes.done);
      }
      return `${formatByteSize(bytes.done)} of ${formatByteSize(bytes.total)}`;
    }
    const coverage = props.controller.vectors();
    const counts = `${formatCount(coverage.embedded)} of ${formatCount(coverage.total)} chunks`;
    return props.controller.kind() === "waiting" ? counts : `Embedding ${counts}`;
  };
  return (
    <View
      testID="memory-sem-progress"
      class="flex-row items-center gap-2.5 pl-[26px]"
    >
      <View class="w-[420px] flex-none">
        <ProgressBar
          value={percent()}
          thick
          testID="memory-sem-bar"
          accessibilityLabel={downloading() ? "Model download" : "Embedding progress"}
        />
      </View>
      <Text
        testID="memory-sem-bar-text"
        class="flex-none text-[12px] leading-[16px] text-foreground tabular-nums"
      >
        {label()}
      </Text>
      <If when={props.controller.kind() === "indexing"}>
        <Text
          testID="memory-sem-pace"
          class="flex-none text-[12px] leading-[16px] text-muted-foreground"
        >
          {props.controller.pace() === "fast" ? "fast — machine idle" : "throttled"}
        </Text>
      </If>
      <If when={props.controller.kind() === "paused" && props.controller.pauseChip() != null}>
        <Badge
          status="paused"
          label={props.controller.pauseChip() ?? "Paused"}
          testID="memory-sem-paused-chip"
        />
      </If>
    </View>
  );
}

function keptCopy(controller: SemanticSearchController): string {
  const bytes = controller.model()?.download_bytes;
  const size = bytes != null && bytes > 0 ? ` (${formatByteSize(bytes)})` : "";
  return `Turned off. The model is kept${size} so turning on again is instant. Remove it in Settings › Data.`;
}
