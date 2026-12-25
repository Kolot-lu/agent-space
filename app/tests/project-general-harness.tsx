import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { ChangesetDto } from "../src/generated";
import { createChangesetFakeClient } from "../src/features/changesets/changeset-fake-client";
import { answerHarness } from "../src/features/changesets/changeset-harness-answer";
import {
  CHANGESET_PROJECT,
  historyChangesets,
  reviewChangeset,
} from "../src/features/changesets/changeset-fixtures";
import { ProjectGeneralSettings } from "../src/features/settings/project-general";

export type GeneralHarnessMode = "onboard" | "onboard-last";

/** Project General with the onboarding card, answered by the changesets fake daemon. */
export function mountGeneralHarness(mode: GeneralHarnessMode): void {
  function Harness() {
    const last = signal("");
    const log = { value: "" };
    const sheet = signal<ChangesetDto>(reviewChangeset());
    const pending = signal<ChangesetDto[]>([]);
    const history = signal<ChangesetDto[]>(historyChangesets());
    const fake = createChangesetFakeClient((command) =>
      answerHarness(command, last, log, sheet, pending, history, mode),
    );
    return (
      <View class="flex-1 bg-background">
        <If when={fake.ready()}>
          <ProjectGeneralSettings client={fake.client} project={CHANGESET_PROJECT} />
        </If>
      </View>
    );
  }
  mount(() => (
    <Window id="main" title="General">
      <Harness />
    </Window>
  ));
}
