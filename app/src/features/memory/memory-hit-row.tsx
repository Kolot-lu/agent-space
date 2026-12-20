import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { MemoryHit } from "../../api";
import { Chip, Icon } from "../../ui";
import { hitKey, isStaticHit, kindIcon, kindLabel } from "./record-kinds";

export type MemoryHitRowProps = {
  readonly hit: MemoryHit;
  readonly selected: boolean;
  readonly onPress: () => void;
};

/**
 * One search result: icon, title, type, snippet, path and optional score.
 * Plan hits are not clickable until a plan screen exists.
 */
export function MemoryHitRow(props: MemoryHitRowProps) {
  if (isStaticHit(props.hit.kind)) {
    return (
      <View
        testID={`memory-hit-${hitKey(props.hit)}`}
        accessibilityLabel={props.hit.title}
        class="w-full flex-row items-start gap-3 px-3 py-2.5 border-b border-line"
      >
        <HitBody hit={props.hit} />
      </View>
    );
  }
  return (
    <NshButton
      testID={`memory-hit-${hitKey(props.hit)}`}
      selected={props.selected}
      onPress={props.onPress}
      accessibilityLabel={props.hit.title}
      class={[
        "w-full flex-row items-start gap-3 px-3 py-2.5 border-b border-line",
        props.selected ? "bg-accent-soft" : "hover:bg-surface-2 active:bg-surface-3",
      ].join(" ")}
    >
      <HitBody hit={props.hit} />
    </NshButton>
  );
}

function HitBody(props: { readonly hit: MemoryHit }) {
  return (
    <>
      <Icon name={kindIcon(props.hit.kind)} size={16} color="fg-2" decorative />
      <View class="flex-1 min-w-0 gap-0.5">
        <View class="flex-row items-center gap-2 flex-wrap">
          <Text
            class={[
              "text-[13px] leading-[18px] font-semibold text-foreground",
              props.hit.kind === "symbol" ? "font-mono" : "",
            ].join(" ")}
          >
            {props.hit.title}
          </Text>
          <Chip label={kindLabel(props.hit.kind)} />
          <If
            when={
              props.hit.supersedes_title != null &&
              props.hit.supersedes_title !== ""
            }
          >
            <Chip
              label={`supersedes ${props.hit.supersedes_title ?? ""}`}
              icon="history"
            />
          </If>
        </View>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">
          {props.hit.snippet}
        </Text>
        <If when={props.hit.path != null && props.hit.path !== ""}>
          <Text class="text-[12px] leading-[16px] font-mono text-fg-3">
            {props.hit.path ?? ""}
          </Text>
        </If>
      </View>
      <If when={props.hit.score != null}>
        <Text class="text-[12px] leading-[16px] text-fg-3 tabular-nums">
          {formatScore(props.hit.score ?? 0)}
        </Text>
      </If>
    </>
  );
}

function formatScore(score: number): string {
  return score.toFixed(2);
}
