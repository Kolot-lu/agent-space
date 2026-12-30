import type { JSX } from "nsh";
import type { DaemonClient, ProjectIconCache } from "../../api";
import type { AgentId, LimitState, Project } from "../../generated";
import type { CommandsStore } from "../commands";
import type { SessionsStore } from "../sessions";
import type { ProviderSetupStore } from "../providers";
import type { ProjectSettingsSection } from "../settings";
import type { WorkspaceDevice } from "./agent-side-panel";

export type WorkspaceScreenProps = {
  readonly project: Project;
  readonly client: DaemonClient;
  readonly iconCache?: ProjectIconCache;
  /** Session-owned commands store (waiting lines on agent rows). */
  readonly commandsStore?: CommandsStore;
  /** Session-owned agent session slots (sidebar chip, queued / asleep states). */
  readonly sessionsStore?: SessionsStore;
  readonly onBack?: () => void;
  readonly onProviders?: () => void;
  readonly onSettings?: () => void;
  readonly onCommands?: () => void;
  /** From the provider setup store for Models / New agent chips. */
  readonly isReady?: (provider: string) => boolean;
  /** Provider setup store: inline sign-in in the New agent sheet. */
  readonly providerSetup?: ProviderSetupStore;
  /** Controlled quick switcher open state (top bar ⌘K). */
  readonly switcherOpen?: boolean;
  readonly onSwitcherOpenChange?: (open: boolean) => void;
  /** Gives the shell top bar the pending permission count; returns the unbind function. */
  readonly bindPendingCount?: (count: () => number) => () => void;
  /** Registers "open first agent with a pending request" for the top bar. */
  readonly onBindOpenFirstPending?: (handler: (() => void) | null) => void;
  /** Active provider limits from the session. */
  readonly limits?: readonly LimitState[];
  readonly limitsNowMs?: number;
  /** Registers "open waiting agent by id" for top-bar limit chips. */
  readonly onBindOpenWaitingAgent?: (
    handler: ((agentId: AgentId) => void) | null,
  ) => void;
  readonly projectSettingsSection?: ProjectSettingsSection | null;
  readonly onProjectSettingsSectionApplied?: () => void;
  /** When true, open the Memory pane (from Settings › Data). */
  readonly openMemory?: boolean;
  readonly onOpenMemoryApplied?: () => void;
  /** A question to show in "Needs you", from a pressed notification. */
  readonly openQuestionId?: string | null;
  readonly onOpenQuestionApplied?: () => void;
  /** An agent or task of this project to show, from the Commands page. */
  readonly openTarget?: { readonly kind: "agent" | "task"; readonly id: string } | null;
  readonly onOpenTargetApplied?: () => void;
  /** Remote device of this session; omitted on this device. */
  readonly device?: WorkspaceDevice;
  /** Shell part of the sidebar above the project section (brand, devices, projects). */
  readonly sidebarTop?: JSX.Element;
  /** Shell footer of the sidebar (Devices, Commands, Settings, Providers). */
  readonly sidebarFooter?: JSX.Element;
  /** True while an app page (`children`) fills the main area instead of the project panes. */
  readonly pageActive?: boolean;
  /** The app page shown while `pageActive`. */
  readonly children?: JSX.Element;
  /** The user picked a project destination: the shell leaves the app page. */
  readonly onShowProject?: () => void;
};
