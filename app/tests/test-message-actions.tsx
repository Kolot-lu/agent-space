import { Text, View, mount } from "nsh";
import { Window } from "nsh/desktop";
import type { ServerMessage } from "../src/generated";
import { selectedChangesetId } from "../src/features/changesets";
import { SAMPLE_WORKSPACE_PROJECT, WorkspaceScreen } from "../src/features/workspace";
import { Button } from "../src/ui";
import { createFakeWorkspaceClient } from "./fake-workspace-client";
import { MA_PROJECT, createMessageActionsState } from "./message-actions-fake";

/**
 * Workspace with targeted messages: Approve/Reject/Open, live reload and the Rules badge.
 */
function Harness() {
  const state = createMessageActionsState();
  const { client, ready, reply } = createFakeWorkspaceClient(state.answer);

  function pushRulesChanged(): void {
    state.proposed.set(state.proposed().slice(1));
    reply({ type: "event", event: { type: "rules_changed", project_id: MA_PROJECT } } as ServerMessage);
  }

  return (
    <View class="flex-1">
      <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border flex-none">
        <Button label="Rules changed" size="sm" testID="ma-rules-changed" onPress={pushRulesChanged} />
        <Text testID="ma-review" class="text-[12px] text-muted-foreground">
          {`review:${selectedChangesetId(SAMPLE_WORKSPACE_PROJECT.id) ?? "none"}`}
        </Text>
        <Text testID="ma-log" class="h-px opacity-0">
          {state.log()}
        </Text>
      </View>
      <If when={ready()}>
        <View class="flex-1 min-h-0">
          <WorkspaceScreen project={SAMPLE_WORKSPACE_PROJECT} client={client} onBack={() => undefined} />
        </View>
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
