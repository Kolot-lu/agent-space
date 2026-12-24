import { Text, View, cleanup, effect, signal } from "nsh";
import type { QuitChoice } from "../../api";
import { AlertDialog, Button, Icon, Panel, SegmentedControl, StatusDot } from "../../ui";
import {
  QUIT_CHOICE_OPTIONS,
  serviceStatus,
  startedByLabel,
  uptimeLabel,
  workSummary,
  type BackgroundServiceModel,
} from "./background-service";
import { ResourceRow } from "./resources-limits-card";

export type BackgroundServiceCardProps = {
  readonly model: BackgroundServiceModel;
  /** The app is connected to the local daemon. */
  readonly connected: boolean;
  /** Live agent sessions on this machine; null while unknown. */
  readonly liveAgents: number | null;
  /** Clock for the uptime (tests pin it). */
  readonly nowMs?: () => number;
};

/**
 * Settings › Resources card "Background service": whether KAS runs, who started it, uptime,
 * live agents, the remote-devices link, what quitting the app does, and Stop / Start.
 */
export function BackgroundServiceCard(props: BackgroundServiceCardProps) {
  const model = props.model;
  const now = signal((props.nowMs ?? Date.now)());
  effect(() => {
    const timer = setInterval(() => now.set((props.nowMs ?? Date.now)()), 60_000);
    void model.refreshSidecar();
    cleanup(() => clearInterval(timer));
  });
  const status = () => serviceStatus(model.service(), props.connected);
  const running = () => model.service() === "running" && props.connected;
  const managed = () => model.run()?.startedBy === "service";
  const details = () => {
    const run = model.run();
    if (!running() || run == null) {
      return "Agents run only while the service runs.";
    }
    return `Started by ${startedByLabel(run).toLowerCase()} · up ${uptimeLabel(run.startedAtMs, now())}`;
  };

  return (
    <Panel testID="background-service-card" class="px-4 py-1">
      <View class="flex-row items-center gap-2.5 py-2.5 border-b border-border flex-wrap">
        <Icon name="power" size={12} color="fg-2" decorative />
        <Text class="flex-1 text-[13px] font-semibold text-foreground">Background service</Text>
        <Text class="text-[12px] text-fg-3">
          KAS runs agents in a background service that can outlive this window.
        </Text>
      </View>
      <ResourceRow title="Status" help={details()} testID="background-service-status" wrap>
        <View class="flex-row items-center gap-1.5">
          <StatusDot toneClass={status().tone} accessibilityLabel={status().label} />
          <Text testID="background-service-state" class="text-[13px] text-foreground">
            {status().label}
          </Text>
        </View>
      </ResourceRow>
      <ResourceRow
        title="Live agents"
        help={
          running()
            ? `Remote devices link: ${sidecarLabel(model.sidecar())}.`
            : "The remote devices link stops with the service."
        }
        testID="background-service-agents"
      >
        <Text testID="background-service-live" class="text-[13px] font-mono text-foreground">
          {running() && props.liveAgents != null ? String(props.liveAgents) : "—"}
        </Text>
      </ResourceRow>
      <ResourceRow
        title="When I quit KAS"
        help="What happens to running agents, commands and merges. With nothing running, quitting stops the service."
        testID="background-service-quit"
        wrap
      >
        <SegmentedControl
          options={QUIT_CHOICE_OPTIONS}
          value={model.choice()}
          testID="background-service-quit-seg"
          accessibilityLabel="When I quit KAS"
          onChange={(value: QuitChoice) => void model.setChoice(value)}
        />
      </ResourceRow>
      <ServiceAction model={model} running={running()} managed={managed()} />
      <If when={model.error()}>
        {(message) => (
          <Text testID="background-service-error" class="pb-3 text-[12px] text-destructive">
            {message()}
          </Text>
        )}
      </If>
      <StopServiceConfirm model={model} />
    </Panel>
  );
}

function sidecarLabel(up: boolean | null): string {
  if (up == null) {
    return "checking";
  }
  return up ? "running" : "not running";
}

function ServiceAction(props: {
  readonly model: BackgroundServiceModel;
  readonly running: boolean;
  readonly managed: boolean;
}) {
  const model = props.model;
  const help = () => {
    if (props.managed) {
      return "Managed by system service. Stop it with `kas service uninstall` or your service manager.";
    }
    return props.running
      ? "Stops running work and the service. You can start it again here or from the top bar."
      : "Starts the service so agents can run.";
  };
  return (
    <ResourceRow
      title={props.running ? "Stop KAS service" : "Start KAS service"}
      help={help()}
      testID="background-service-action"
      wrap
      last
    >
      <If
        when={props.running}
        else={
          <Button
            label="Start KAS service"
            icon="power"
            testID="background-service-start"
            busy={model.service() === "starting"}
            disabled={model.service() === "starting" || props.managed}
            onPress={() => void model.startService()}
          />
        }
      >
        <Button
          label="Stop KAS service"
          variant="dangerOutline"
          icon="power"
          testID="background-service-stop"
          busy={model.service() === "stopping"}
          disabled={props.managed || model.service() === "stopping"}
          onPress={() => void model.requestStopService()}
        />
      </If>
    </ResourceRow>
  );
}

function StopServiceConfirm(props: { readonly model: BackgroundServiceModel }) {
  const model = props.model;
  const stopping = () => model.service() === "stopping";
  const title = () => {
    const prompt = model.stopConfirm();
    return prompt == null ? "" : `${workSummary(prompt.work)}. Stop the service?`;
  };
  return (
    <AlertDialog
      open={model.stopConfirm() != null}
      title={title()}
      description="Stopping the service stops this work now. You can continue each agent after you start the service again."
      busy={stopping()}
      onDismiss={model.cancelStopService}
      testID="background-service-confirm"
      actions={
        <>
          <Button
            label="Cancel"
            testID="background-service-confirm-cancel"
            disabled={stopping()}
            onPress={model.cancelStopService}
          />
          <Button
            label="Stop service"
            variant="danger"
            testID="background-service-confirm-stop"
            busy={stopping()}
            disabled={stopping()}
            onPress={() => void model.confirmStopService()}
          />
        </>
      }
    />
  );
}
