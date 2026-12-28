import { Text, View } from "nsh";
import type { CommandLimits, SystemLoad } from "../../generated";
import { Icon, Panel, ProgressBar, Stepper } from "../../ui";
import { formatRamUsedOfTotal } from "./format";

export type DeviceHeaderProps = {
  readonly deviceName?: string;
  readonly deviceMeta?: string;
  readonly load: SystemLoad | null;
  readonly limits: CommandLimits | null;
  readonly onHeavyChange: (value: number) => void;
  readonly busy?: boolean;
};

/**
 * This-device load gauges and Heavy-at-once stepper (switcher slot left empty).
 */
export function DeviceHeader(props: DeviceHeaderProps) {
  const name = () => props.deviceName ?? "This computer";
  const meta = () => props.deviceMeta ?? "";
  const ram = () => props.load?.ram_used_percent ?? 0;
  const cpu = () => props.load?.cpu_percent ?? 0;
  const heavy = () => props.limits?.heavy_cap ?? 1;
  const ramWaitAbove = () =>
    props.limits != null ? 100 - props.limits.min_ram_available_percent : 85;
  const ramTone = () => {
    const value = ram();
    const warnAt = ramWaitAbove();
    if (value >= warnAt) {
      return "warn" as const;
    }
    return "default" as const;
  };
  const ramGb = () => {
    const load = props.load;
    if (load == null) {
      return "";
    }
    return formatRamUsedOfTotal(load.ram_used_percent, load.ram_total_bytes);
  };
  const guardNote = () => {
    const limits = props.limits;
    if (limits == null) {
      return "";
    }
    const ramAbove = 100 - limits.min_ram_available_percent;
    return `Memory guard: heavy commands wait while RAM is above ${ramAbove} % or CPU above ${limits.max_cpu_percent} %.`;
  };

  return (
    <View class="gap-2" testID="commands-device-header">
      <View class="flex-row items-start gap-3 flex-wrap">
        <View class="flex-1 min-w-[240px] gap-1">
          <Text
            testID="commands-title"
            class="text-[20px] leading-[26px] font-semibold text-foreground"
          >
            Commands
          </Text>
          <Text class="text-[13px] leading-[18px] text-muted-foreground">
            Tests, end-to-end runs and builds that agents start. Heavy ones queue
            so the device stays responsive.
          </Text>
        </View>
        {/* Device switcher slots in here in a later phase. */}
        <View testID="commands-device-switcher-slot" class="h-[28px] min-w-[8px]" />
      </View>

      <Panel
        testID="commands-load-panel"
        class="px-3.5 py-3 flex-row items-center gap-5 flex-wrap"
      >
        <View class="flex-row items-center gap-2 min-w-[160px]">
          <Icon name="cpu" size={16} color="fg-2" decorative />
          <View class="gap-0.5 min-w-0">
            <Text
              testID="commands-device-name"
              class="text-[13px] font-semibold text-foreground"
            >
              {name()}
            </Text>
            <If when={meta() !== ""}>
              <Text class="text-[12px] text-fg-3 truncate">{meta()}</Text>
            </If>
          </View>
        </View>
        <If when={props.load != null}>
          <View class="flex-row items-center gap-1.5 flex-1 min-w-[160px]">
            <Icon name="ram" size={12} color="fg-3" decorative />
            <Text class="text-[12px] text-muted-foreground w-[30px]">RAM</Text>
            <ProgressBar
              value={ram()}
              thick
              tone={ramTone()}
              testID="commands-ram-bar"
              accessibilityLabel={`RAM ${ram()} %`}
              class="flex-1 max-w-[200px]"
            />
            <Text
              testID="commands-ram-pct"
              class="text-[12px] font-semibold tabular-nums w-[38px] text-foreground"
            >
              {() => `${ram()} %`}
            </Text>
            <Text class="text-[12px] text-fg-3">{ramGb()}</Text>
          </View>
          <View class="flex-row items-center gap-1.5 flex-1 min-w-[140px]">
            <Icon name="cpu" size={12} color="fg-3" decorative />
            <Text class="text-[12px] text-muted-foreground w-[30px]">CPU</Text>
            <ProgressBar
              value={cpu()}
              thick
              testID="commands-cpu-bar"
              accessibilityLabel={`CPU ${cpu()} %`}
              class="flex-1 max-w-[200px]"
            />
            <Text
              testID="commands-cpu-pct"
              class="text-[12px] font-semibold tabular-nums w-[38px] text-foreground"
            >
              {() => `${cpu()} %`}
            </Text>
          </View>
          <View class="flex-row items-center gap-2">
            <Text
              testID="commands-heavy-label"
              class="text-[12px] text-muted-foreground"
            >
              Heavy at once
            </Text>
            <Stepper
              value={heavy()}
              min={1}
              max={8}
              disabled={props.busy}
              testID="commands-heavy-stepper"
              accessibilityLabel="Heavy commands at once"
              onChange={props.onHeavyChange}
            />
          </View>
        </If>
      </Panel>

      <If when={guardNote() !== ""}>
        <View class="flex-row items-center gap-1.5 -mt-1">
          <Icon name="shield" size={12} color="fg-3" decorative />
          <Text
            testID="commands-memory-guard-note"
            class="text-[12px] leading-[16px] text-fg-3 flex-1"
          >
            {guardNote()}
          </Text>
        </View>
      </If>
    </View>
  );
}
