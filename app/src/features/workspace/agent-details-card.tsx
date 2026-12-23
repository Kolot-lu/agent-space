import { Text, View } from "nsh";
import type { Agent } from "../../generated";
import { displayProjectPath } from "../../ui";
import { ReadOnlyCheckouts, readOnlyCheckouts } from "./read-only-checkouts";
import { formatTokenUsageDetail } from "./token-format";

export type AgentDetailsCardProps = {
  readonly agent: Agent;
  readonly providerLabel: string;
  readonly modelLabel: string;
  /** Remote device name; paths from it are shown as given. */
  readonly remoteDevice?: string;
};

type Fact = readonly [label: string, value: string, mono: boolean];

/** Facts the app already has for the agent; what `Agent` does not carry is left out. */
function factsOf(props: AgentDetailsCardProps): Fact[] {
  const { agent } = props;
  const facts: Fact[] = [
    ["Role", agent.role, false],
    ["Provider", props.providerLabel, false],
    ["Model", props.modelLabel, false],
  ];
  if (agent.workspace != null) {
    const label = agent.workspace.kind === "worktree" ? "Worktree" : "Folder";
    facts.push([label, displayProjectPath(agent.workspace.cwd, props.remoteDevice), true]);
  }
  facts.push(["Tokens", formatTokenUsageDetail(agent.token_usage) || "none yet", false]);
  return facts;
}

/** Details tab of the agent side column (design `Agent` section, label / value rows). */
export function AgentDetailsCard(props: AgentDetailsCardProps) {
  return (
    <View testID="agent-details" class="gap-2">
      <Text class="text-[11px] font-semibold uppercase tracking-wider text-fg-3">Agent</Text>
      <Each of={factsOf(props)} key={(fact: Fact) => fact[0]}>
        {(fact) => (
          <View class="flex-row gap-3 items-start">
            <Text class="w-[72px] flex-none text-[12px] leading-[18px] text-fg-3">{fact()[0]}</Text>
            <Text
              testID={`agent-details-${fact()[0].toLowerCase()}`}
              class={`flex-1 min-w-0 leading-[18px] text-foreground ${fact()[2] ? "font-mono text-[11.5px]" : "text-[13px]"}`}
            >
              {fact()[1]}
            </Text>
          </View>
        )}
      </Each>
      <If when={readOnlyCheckouts(props.agent).length > 0}>
        <ReadOnlyCheckouts
          checkouts={readOnlyCheckouts(props.agent)}
          remoteDevice={props.remoteDevice}
        />
      </If>
    </View>
  );
}
