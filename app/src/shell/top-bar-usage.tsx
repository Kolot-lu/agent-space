import { Text, View, signal } from "nsh";
import { Button as NshButton, Popover } from "nsh/base";
import type { AccountUsageDto, ProviderInfo, UsageWindowDto } from "../generated";
import { Icon, ProgressBar, formatByteSize } from "../ui";
import {
  formatTokenAmount,
  highestKnownPercent,
  usageButtonA11y,
  usageButtonVisible,
  usageProviderBlocks,
  type UsageMeterRow,
  type UsagePoolBlock,
  type ProviderReady,
  type UsageProviderBlock,
} from "./usage-format";

export type TopBarUsageProps = {
  readonly usage: readonly AccountUsageDto[];
  readonly providers: readonly ProviderInfo[];
  readonly nowMs?: number;
  /** Hides providers that are not set up. Omitted: show all. */
  readonly isReady?: ProviderReady;
  readonly todayTokens?: number | null;
  readonly keptOut?: {
    raw: number;
    delivered: number;
    window?: UsageWindowDto;
  } | null;
  readonly onOpen?: () => void;
};

/**
 * Top-bar Usage button and "Usage & limits" popover.
 */
export function TopBarUsage(props: TopBarUsageProps) {
  const open = signal(false);

  function setOpen(next: boolean): void {
    open.set(next);
    if (next) {
      props.onOpen?.();
    }
  }

  return (
    <If
      when={usageButtonVisible(props.usage, props.providers, props.isReady)}
    >
      <Popover
        open={open()}
        onOpenChange={(event) => setOpen(event.open)}
        placement="bottom"
        align="end"
        offset={6}
        margin={8}
        popupClass="w-[440px] rounded-(--radius-panel) border border-border bg-popover p-3.5 shadow-sm transition-opacity duration-150 ease-out"
        popupStartingClass="opacity-0"
        popupEndingClass="opacity-0"
        trigger={<UsageTrigger usage={props.usage} open={open()} />}
      >
        <View
          testID="top-bar-usage-popover"
          accessibilityLabel="Usage and limits"
          class="w-full flex-col gap-3"
        >
          <Text class="text-[13px] font-semibold text-foreground">
            Usage & limits
          </Text>
          <If when={props.todayTokens != null}>
            <Text
              testID="top-bar-usage-today"
              class="text-[12px] text-muted-foreground tabular-nums"
            >
              {`Today ${formatTokenAmount(props.todayTokens ?? 0)}`}
            </Text>
          </If>
          <If when={keptOutVisible(props.keptOut)}>
            <Text
              testID="top-bar-usage-kept-out"
              class="text-[12px] text-muted-foreground tabular-nums"
            >
              {keptOutCopy(props.keptOut)}
            </Text>
          </If>
          <Each
            of={usageProviderBlocks(
              props.usage,
              props.providers,
              props.nowMs ?? Date.now(),
              props.isReady,
            )}
            key={(block: UsageProviderBlock) => block.provider}
          >
            {(block) => <UsageProviderCard block={block} />}
          </Each>
        </View>
      </Popover>
    </If>
  );
}

function UsageTrigger(props: {
  readonly usage: readonly AccountUsageDto[];
  readonly open: boolean;
}) {
  return (
    <NshButton
      testID="top-bar-usage"
      accessibilityLabel={usageButtonA11y(highestKnownPercent(props.usage))}
      hasPopup
      expanded={props.open}
      class="flex-row items-center gap-1 h-(--control-h-sm) px-2 rounded-(--radius-sm) border border-border bg-card hover:bg-surface-2 active:bg-surface-3"
    >
      <Icon name="activity" size={12} color="foreground" decorative />
      <Text class="text-[12px] text-foreground">Usage</Text>
      <If when={highestKnownPercent(props.usage) != null}>
        <Text
          testID="top-bar-usage-percent"
          class="text-[12px] font-semibold text-foreground tabular-nums"
        >
          {`${highestKnownPercent(props.usage)}%`}
        </Text>
      </If>
    </NshButton>
  );
}

/** One provider's windows, shared by the popover and the usage page. */
export function UsageProviderCard(props: {
  readonly block: () => UsageProviderBlock;
}) {
  return (
    <View
      testID={`top-bar-usage-provider-${props.block().provider}`}
      class="w-full flex-col gap-1.5"
    >
      <Text class="text-[13px] font-semibold text-foreground">
        {props.block().name}
      </Text>
      <If when={props.block().empty != null}>
        <Text
          testID={`top-bar-usage-empty-${props.block().provider}`}
          class="text-[12px] text-muted-foreground"
        >
          {props.block().empty ?? ""}
        </Text>
      </If>
      <Each
        of={[...props.block().pools]}
        key={(pool: UsagePoolBlock) => pool.key}
      >
        {(pool) => <UsagePoolView pool={pool} />}
      </Each>
      <If when={props.block().asOf != null}>
        <Text
          testID={`top-bar-usage-asof-${props.block().provider}`}
          class="text-[12px] text-muted-foreground"
        >
          {props.block().asOf ?? ""}
        </Text>
      </If>
    </View>
  );
}

function UsagePoolView(props: { readonly pool: () => UsagePoolBlock }) {
  return (
    <View class="w-full">
      <If when={props.pool().kind === "unavailable"}>
        <Text
          testID={`top-bar-usage-unavailable-${unavailableKey(props.pool())}`}
          class="text-[12px] text-muted-foreground"
        >
          {unavailableLine(props.pool())}
        </Text>
      </If>
      <If when={props.pool().kind === "meters"}>
        <View class="w-full flex-col gap-1.5">
          <Each
            of={meterRows(props.pool())}
            key={(row: UsageMeterRow) => row.key}
          >
            {(row) => <UsageMeterLine row={row} />}
          </Each>
        </View>
      </If>
    </View>
  );
}

function UsageMeterLine(props: { readonly row: () => UsageMeterRow }) {
  return (
    <View
      testID={`top-bar-usage-row-${props.row().key}`}
      class="w-full flex-row items-center gap-2"
    >
      <Text
        testID={`top-bar-usage-label-${props.row().key}`}
        class="w-[88px] shrink-0 text-[12px] text-muted-foreground"
      >
        {props.row().label}
      </Text>
      <View class="shrink-0" style={{ width: 120 }}>
        <ProgressBar
          value={props.row().barPercent}
          thick
          tone={props.row().warn ? "warn" : "default"}
          class="w-full"
          testID={`top-bar-usage-bar-${props.row().key}`}
          accessibilityLabel={`${props.row().label} ${props.row().text}`}
        />
      </View>
      <View class="w-[188px] shrink-0 flex-row items-center gap-1">
        <If when={props.row().warn}>
          <Icon name="warn" size={12} color="s-wait" decorative />
        </If>
        <Text
          testID={`top-bar-usage-text-${props.row().key}`}
          class={
            props.row().warn
              ? "text-[12px] text-s-wait tabular-nums"
              : "text-[12px] text-foreground tabular-nums"
          }
        >
          {props.row().text}
        </Text>
      </View>
    </View>
  );
}

function unavailableKey(pool: UsagePoolBlock): string {
  return pool.kind === "unavailable" ? pool.key : pool.key;
}

function unavailableLine(pool: UsagePoolBlock): string {
  return pool.kind === "unavailable" ? pool.line : "";
}

function meterRows(pool: UsagePoolBlock): UsageMeterRow[] {
  return pool.kind === "meters" ? [...pool.rows] : [];
}

function keptOutVisible(
  keptOut: TopBarUsageProps["keptOut"],
): boolean {
  return keptOut != null && keptOut.raw > 0;
}

function keptOutCopy(keptOut: TopBarUsageProps["keptOut"]): string {
  if (keptOut == null) {
    return "";
  }
  return keptOutLine(
    keptOut.raw,
    keptOut.delivered,
    keptOutWindowWord(keptOut.window ?? "last7_days"),
    formatByteSize,
  );
}

const KEPT_OUT_WINDOW: Record<UsageWindowDto, string> = {
  today: "today",
  last7_days: "last 7 days",
  this_week: "this week",
  this_month: "this month",
  all: "all time",
};

/** Window word for the kept-out line; matches `session.usage` query windows. */
export function keptOutWindowWord(window: UsageWindowDto): string {
  return KEPT_OUT_WINDOW[window];
}

/** Popover line for bytes kept out of agent context. */
export function keptOutLine(
  raw: number,
  delivered: number,
  windowWord: string,
  formatSize: (bytes: number) => string,
): string {
  const kept = Math.max(0, raw - delivered);
  const tokens = formatTokenAmount(Math.round(kept / 4));
  return `Kept out of context ${windowWord}: ${formatSize(kept)} (≈ ${tokens})`;
}
