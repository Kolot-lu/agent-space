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
  /** Reports pending permission count to the shell top bar. */
  readonly onPendingCountChange?: (count: number) => void;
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
  /** Remote device of this session; omitted on this device. */
  readonly device?: WorkspaceDevice;
};
