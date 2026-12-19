import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { AccountUsageDto, ProviderInfo } from "../src/generated";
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
import { createAccountUsageSession } from "../src/shell/account-usage-session";
import {
  SAMPLE_ACCOUNT_USAGE_CLAUDE,
  SAMPLE_ACCOUNT_USAGE_UNKNOWN,
  SAMPLE_ACCOUNT_USAGE_WARN,
  USAGE_NOW_MS,
} from "../src/shell/usage-sample";

const BACKEND = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";

/** Short names matching the TopBar design screenshots. */
const USAGE_PROVIDERS: readonly ProviderInfo[] = [
  { ...SAMPLE_PROVIDERS[0]!, display_name: "Claude" },
  { ...SAMPLE_PROVIDERS[1]!, display_name: "Cursor" },
  ...SAMPLE_PROVIDERS.slice(2),
];

export type UsageHarnessView =
  | "button"
  | "no-percent"
  | "hidden"
  | "popover"
  | "warn";

function usageFor(view: UsageHarnessView): AccountUsageDto[] {
  if (view === "hidden" || view === "no-percent") {
    return view === "no-percent" ? [SAMPLE_ACCOUNT_USAGE_UNKNOWN] : [];
  }
  if (view === "warn") {
    return [SAMPLE_ACCOUNT_USAGE_WARN];
  }
  return [SAMPLE_ACCOUNT_USAGE_CLAUDE];
}

function providersFor(view: UsageHarnessView): readonly ProviderInfo[] {
  if (view === "hidden") {
    return [];
  }
  return USAGE_PROVIDERS;
}

/**
 * Workspace + top bar fixtures for account-usage screenshots and tests.
 */
export function UsageHarness(props: { readonly view: UsageHarnessView }) {
  const usageSeed = usageFor(props.view);
  const providers = providersFor(props.view);
  const session = createAccountUsageSession();
  session.seed(usageSeed);
  const ordered = sortAgents([...SAMPLE_AGENTS]);
  const selection = signal<WorkspaceSelection>({
    type: "agent",
    id: BACKEND,
  });
  const selected = () => {
    const sel = selection();
    if (sel.type !== "agent") {
      return null;
    }
    return ordered.find((agent) => agent.id === sel.id) ?? null;
  };

  return (
    <View testID="usage-root" class="flex-1 bg-background">
      <TopBar
        screen="workspace"
        status="open"
        detail=""
        showBrand
        devMode={false}
        showProjects
        project={SAMPLE_WORKSPACE_PROJECT}
        projects={[SAMPLE_WORKSPACE_PROJECT]}
        ramPercent={64}
        cpuPercent={42}
        usage={session.usage()}
        usageProviders={providers}
        usageNowMs={USAGE_NOW_MS}
        onUsageOpen={() => {
          void session.refresh();
        }}
        onProviders={() => undefined}
        onSettings={() => undefined}
        onGallery={() => undefined}
        onProjects={() => undefined}
        onPanic={() => undefined}
      />
      <View class="flex-1 flex-row min-h-0">
        <AgentsSidebar
          project={SAMPLE_WORKSPACE_PROJECT}
          agents={ordered}
          selection={selection()}
          onSelectFeed={() => selection.set({ type: "feed" })}
          onSelect={(agent) =>
            selection.set({ type: "agent", id: agent.id })
          }
        />
        <AgentDetail agent={selected()} />
      </View>
    </View>
  );
}

export function mountUsageView(view: UsageHarnessView): void {
  mount(() => (
    <Window id="main" title={`usage-${view}`}>
      <UsageHarness view={view} />
    </Window>
  ));
}
