import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import { openChangesetReview } from "../src/features/changesets";
import { SAMPLE_WORKSPACE_PROJECT, WorkspaceScreen } from "../src/features/workspace";
import { Button } from "../src/ui";
import { CP_ROLES, answerChangesPage } from "./changes-page-fake";
import { createFakeWorkspaceClient } from "./fake-workspace-client";

/**
 * Workspace with open changesets: the Changes sidebar item and badge, the page, and a button
 * standing in for the top-bar chip.
 */
export function mountChangesPageHarness(withPending: boolean): void {
  function Harness() {
    const { client, ready } = createFakeWorkspaceClient((command) =>
      answerChangesPage(command, withPending),
    );
    return (
      <View class="flex-1">
        <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border flex-none">
          <Button
            label="Open roles changeset"
            size="sm"
            testID="cp-open-roles"
            onPress={() => openChangesetReview(CP_ROLES)}
          />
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
}
