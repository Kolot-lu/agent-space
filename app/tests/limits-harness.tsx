import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import type { Agent, LimitState, ProviderInfo } from "../src/generated";
import { SAMPLE_PROVIDERS } from "../src/features/settings/sample-models";
import {
  AgentDetail,
  AgentsSidebar,
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  sortAgents,
  type WorkspaceSelection,
} from "../src/features/workspace";
import { TopBar } from "../src/shell/top-bar";
import {
  bindLimitsFakeDaemon,
  sampleLimitTimeline,
} from "./limits-fake-daemon";

const BACKEND = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
const FRONTEND = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

const RESET = Date.UTC(2026, 5, 18, 15, 0);
const CHECK = Date.UTC(2026, 5, 18, 14, 20);
export const LIMITS_NOW_MS = Date.UTC(2026, 5, 18, 14, 22);

/** Providers with short names matching limit copy / design screenshots. */
const LIMIT_PROVIDERS: readonly ProviderInfo[] = [
  { ...SAMPLE_PROVIDERS[0]!, display_name: "Claude" },
  { ...SAMPLE_PROVIDERS[1]!, display_name: "Cursor" },
  ...SAMPLE_PROVIDERS.slice(2),
];

export type LimitsHarnessView =
  | "detail-known"
  | "detail-unknown"
  | "detail-error"
  | "topbar-one"
  | "topbar-two"
  | "topbar-none"
  | "sidebar";

export const SAMPLE_LIMIT_KNOWN: LimitState = {
  provider: "claude",
  provider_name: "Claude",
  kind: "window_5h",
  resets_at: RESET,
  next_check_at: RESET + 30_000,
  agents: [BACKEND],
};

export const SAMPLE_LIMIT_UNKNOWN: LimitState = {
  provider: "claude",
  provider_name: "Claude",
  kind: "weekly",
  next_check_at: CHECK,
  agents: [BACKEND],
};

export const SAMPLE_LIMIT_CURSOR: LimitState = {
  provider: "cursor",
  provider_name: "Cursor",
  kind: "rate_limit",
  resets_at: RESET,
  next_check_at: RESET + 30_000,
  agents: [FRONTEND],
};

function limitedBackend(resetsAt?: number): Agent {
  return {
    ...SAMPLE_AGENTS[2]!,
    status: {
      type: "waiting_limit",
      provider: "claude",
      ...(resetsAt != null ? { resets_at: resetsAt } : {}),
    },
  };
}

function agentsFor(view: LimitsHarnessView): Agent[] {
  if (view === "topbar-two") {
    return sortAgents([
      {
        ...SAMPLE_AGENTS[0]!,
        status: {
          type: "waiting_limit",
          provider: "cursor",
          resets_at: RESET,
        },
      },
      SAMPLE_AGENTS[1]!,
      limitedBackend(RESET),
      SAMPLE_AGENTS[3]!,
    ]);
  }
  if (view === "topbar-none") {
    return sortAgents([...SAMPLE_AGENTS]);
  }
  return sortAgents([
    SAMPLE_AGENTS[0]!,
    SAMPLE_AGENTS[1]!,
    limitedBackend(view === "detail-unknown" ? undefined : RESET),
    SAMPLE_AGENTS[3]!,
  ]);
}

function limitsFor(view: LimitsHarnessView): LimitState[] {
  if (view === "topbar-none") {
    return [];
  }
  if (view === "topbar-two") {
    return [SAMPLE_LIMIT_KNOWN, SAMPLE_LIMIT_CURSOR];
  }
  if (view === "detail-unknown") {
    return [SAMPLE_LIMIT_UNKNOWN];
  }
  return [SAMPLE_LIMIT_KNOWN];
}

/**
 * Workspace + top bar fixtures for provider-limit UI screenshots and tests.
 */
export function LimitsHarness(props: { readonly view: LimitsHarnessView }) {
  const ordered = agentsFor(props.view);
  const limits = limitsFor(props.view);
  const selection = signal<WorkspaceSelection>({
    type: "agent",
    id: BACKEND,
  });
  const ready = signal(false);
  const socket = new FakeWebSocket({ autoOpen: true });
  const client = createDaemonClient({
    token: "test-token",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });
  const agent = limitedBackend(
    props.view === "detail-unknown" ? undefined : RESET,
  );
  bindLimitsFakeDaemon({
    socket,
    limits,
    mode: props.view === "detail-error" ? "resume_error" : "ok",
    agent,
    events: sampleLimitTimeline({
      agentId: agent.id,
      resetsAt: props.view === "detail-unknown" ? undefined : RESET,
      kind: props.view === "detail-unknown" ? "weekly" : "window_5h",
    }),
    onReady: () => ready.set(true),
  });
  client.start();

  const selected = (): Agent | null => {
    const sel = selection();
    if (sel.type !== "agent") {
      return null;
    }
    return ordered.find((a) => a.id === sel.id) ?? null;
  };

  return (
    <View testID="limits-root" class="flex-1 bg-background">
      <TopBar
        screen="workspace"
        status="open"
        detail=""
        showBrand
        devMode={false}
        showProjects
        project={SAMPLE_WORKSPACE_PROJECT}
        projects={[SAMPLE_WORKSPACE_PROJECT]}
        limits={limits}
        limitsNowMs={LIMITS_NOW_MS}
        onLimitChipPress={() => undefined}
        onProviders={() => undefined}
        onSettings={() => undefined}
        onGallery={() => undefined}
        onProjects={() => undefined}
        onPanic={() => undefined}
      />
      <If when={ready()}>
        <View class="flex-1 flex-row min-h-0">
          <AgentsSidebar
            project={SAMPLE_WORKSPACE_PROJECT}
            agents={ordered}
            selection={selection()}
            providers={LIMIT_PROVIDERS}
            onSelectFeed={() => selection.set({ type: "feed" })}
            onSelect={(agent) =>
              selection.set({ type: "agent", id: agent.id })
            }
          />
          <AgentDetail
            agent={selected()}
            client={client}
            limits={limits}
            nowMs={LIMITS_NOW_MS}
            providers={LIMIT_PROVIDERS}
          />
        </View>
      </If>
    </View>
  );
}

export function mountLimitsView(view: LimitsHarnessView): void {
  mount(() => (
    <Window id="main" title={`limits-${view}`}>
      <LimitsHarness view={view} />
    </Window>
  ));
}
