import { Text, View } from "nsh";
import { Button, Chip, Panel, SegmentedControl, Switch } from "../../ui";
import { formatRelativeTime } from "../storage/format";
import type { InstallMode } from "../../generated";
import type { UpdatesController } from "./controller";

export type UpdatesSettingsProps = {
  readonly controller: UpdatesController;
  /** Frozen clock for tests and screenshots. */
  readonly nowMs?: number;
};

const MODES: readonly { value: InstallMode; label: string }[] = [
  { value: "when_idle", label: "When agents are idle" },
  { value: "manual", label: "Only when I click Update" },
];

/** Settings: version, automatic checks, install mode, last check, Check now. */
export function UpdatesSettings(props: UpdatesSettingsProps) {
  const store = props.controller.store;
  const status = () => store.status();
  const checking = () => store.busy() === "check" || status()?.phase === "checking";
  const lastCheck = () => {
    const at = status()?.last_check_at;
    return at == null
      ? "not checked yet"
      : `checked ${formatRelativeTime(at * 1000, props.nowMs ?? Date.now())}`;
  };
  return (
    <Panel testID="updates-panel" class="px-4 py-3.5 gap-3">
      <If when={status()}>
        {(current) => (
          <>
            <View class="flex-row items-center gap-3 flex-wrap">
              <View class="flex-1 min-w-[240px] gap-0.5">
                <Text class="text-[15px] leading-[20px] font-semibold text-foreground">Updates</Text>
                <Text testID="updates-version" class="text-[13px] leading-[18px] text-muted-foreground">
                  {`Kolot Agent Space ${current().current} · ${lastCheck()}`}
                </Text>
              </View>
              <If when={current().available != null && current().phase !== "idle"}>
                <Chip icon="spark" testID="updates-available" label={`${current().available ?? ""} ${current().phase === "ready" || current().phase === "draining" ? "ready" : "found"}`} />
              </If>
              <Button
                label={checking() ? "Checking…" : "Check now"}
                icon="refresh"
                size="sm"
                testID="updates-check"
                disabled={checking()}
                busy={checking()}
                onPress={() => void store.check()}
              />
            </View>
            <View class="flex-row items-center gap-4">
              <View class="flex-1 gap-0.5">
                <Text class="text-[13px] leading-[18px] font-medium text-foreground">Check automatically</Text>
                <Text class="text-[12px] leading-[16px] text-muted-foreground">
                  Looks for a new release at start and every few hours. A database backup is made before every install.
                </Text>
              </View>
              <Switch
                checked={current().settings.check}
                accessibilityLabel="Check for updates automatically"
                testID="updates-check-auto"
                disabled={store.busy() === "settings"}
                onChange={(check) => void store.setSettings({ check })}
              />
            </View>
            <View class="gap-1.5">
              <Text class="text-[13px] leading-[18px] font-medium text-foreground">Install updates</Text>
              <SegmentedControl
                options={MODES}
                value={current().settings.install}
                accessibilityLabel="When to install updates"
                testID="updates-install-mode"
                disabled={store.busy() === "settings"}
                onChange={(install) => void store.setSettings({ install })}
              />
            </View>
            <If when={!current().can_install}>
              <Text testID="updates-cannot-install" class="text-[12.5px] leading-[17px] text-s-wait">
                {current().cannot_install_reason ??
                  "This build cannot install updates. Update with your package manager or re-run the install script."}
              </Text>
            </If>
          </>
        )}
      </If>
      <If when={status() == null}>
        <Text testID="updates-loading" class="text-[13px] text-muted-foreground">Loading update status…</Text>
      </If>
      <If when={props.controller.error()}>
        {(message) => (
          <Text testID="updates-error" class="text-[12px] leading-[16px] text-destructive">{message()}</Text>
        )}
      </If>
    </Panel>
  );
}
