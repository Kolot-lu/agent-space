import { Scroll, View, signal, windowSize } from "nsh";
import type { DaemonClient, ForwardOps } from "../../api";
import type { Agent } from "../../generated";
import { SegmentedControl } from "../../ui";
import { PreviewPanel, type PreviewPanelProps } from "../preview";
import { AgentDetailsCard } from "./agent-details-card";

/** Window width from which the column is shown; below it the activity stream keeps the room. */
export const SIDE_PANEL_MIN_WINDOW = 1000;

/** The remote device a session talks to; absent for this device. */
export type WorkspaceDevice = {
  readonly name: string;
  /** The daemon granted this laptop view-only access. */
  readonly viewOnly: boolean;
  /** Port forwarding through the sidecar, when it is running. */
  readonly forwards?: ForwardOps;
};

/** Tabs of the agent side column. */
export type SideTab = "details" | "preview";

/** What the host may set on the column: device facts, start tab, test hooks. */
export type AgentSideOptions = Pick<
  AgentSidePanelProps,
  "deviceName" | "viewOnly" | "initialTab" | "onOpenUrl" | "onCopyText" | "forwards"
>;

export type AgentSidePanelProps = {
  readonly agent: Agent;
  readonly client?: DaemonClient;
  readonly providerLabel: string;
  readonly modelLabel: string;
  /** Name of the remote device this agent runs on. */
  readonly deviceName?: string;
  /** This client may only read. */
  readonly viewOnly?: boolean;
  /** Tab to start on. */
  readonly initialTab?: SideTab;
} & Pick<PreviewPanelProps, "onOpenUrl" | "onCopyText" | "forwards">;

/**
 * Right column of the agent view: a Details / Preview switch and the chosen tab
 * (design `Agent inspector`).
 */
export function AgentSidePanel(props: AgentSidePanelProps) {
  const tab = signal<SideTab>(props.initialTab ?? "details");
  return (
    <If when={windowSize().width >= SIDE_PANEL_MIN_WINDOW}>
    <View
      testID="agent-side-panel"
      accessibilityLabel="Agent inspector"
      class="w-[320px] flex-none min-h-0 border-l border-line-2 bg-card"
    >
      <Scroll class="flex-1" contentClass="p-4 gap-[18px]">
        <SegmentedControl<SideTab>
          testID="agent-side-tabs"
          accessibilityLabel="Inspector"
          options={[
            { value: "details", label: "Details" },
            { value: "preview", label: "Preview", icon: "eye" },
          ]}
          value={tab()}
          onChange={(value) => tab.set(value)}
        />
        <If when={tab() === "details"}>
          <AgentDetailsCard
            agent={props.agent}
            providerLabel={props.providerLabel}
            modelLabel={props.modelLabel}
            remoteDevice={props.deviceName}
          />
        </If>
        <If when={props.client != null && tab() === "preview"}>
          <PreviewPanel
            client={props.client!}
            agent={props.agent.id}
            active
            deviceName={props.deviceName}
            viewOnly={props.viewOnly}
            forwards={props.forwards}
            onOpenUrl={props.onOpenUrl}
            onCopyText={props.onCopyText}
          />
        </If>
      </Scroll>
    </View>
    </If>
  );
}
