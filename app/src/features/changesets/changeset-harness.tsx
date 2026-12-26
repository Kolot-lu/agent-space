import { View, cleanup, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { ChangesetDto } from "../../generated";
import { TopBar } from "../../shell/top-bar";
import { ProjectSettingsShell } from "../settings/project-settings-shell";
import { Button } from "../../ui";
import { ChangeHistoryScreen } from "./change-history-screen";
import { createChangesetFakeClient } from "./changeset-fake-client";
import { answerHarness, markPendingApplied } from "./changeset-harness-answer";
import { isHistoryMode } from "./changeset-harness-history";
import { ChangesetReviewScreen } from "./changeset-review-screen";
import {
  CHANGESET_PROJECT,
  HISTORY_NOW_MS,
  OTHER_CHANGESET_ID,
  REVIEW_CHANGESET_ID,
  historyChangesets,
  importReviewChangeset,
  pendingOnlyChangeset,
  reviewChangeset,
} from "./changeset-fixtures";
import { OnboardingScreen } from "./onboarding-screen";
import { PendingChangesBadge } from "./pending-changes-badge";
import { bindChangesNavigator } from "./review-route";
import { ChangesPage } from "./changes-page";

export type ChangesetHarnessMode =
  | "review"
  | "review-shot"
  | "review-import"
  | "onboard"
  | "onboard-last"
  | "onboard-fail"
  | "badge"
  | "badge-empty"
  | "topbar"
  | "history"
  | "history-shot"
  | "nav"
  | "nav-empty";

/**
 * Fake-daemon harness for review, onboarding, the pending badge and history.
 */
export function mountChangesetHarness(mode: ChangesetHarnessMode): void {
  function Harness() {
    const last = signal("");
    const log = { value: "" };
    const sheet = signal(
      mode === "review-import" ? importReviewChangeset() : reviewChangeset(),
    );
    const pending = signal(
      mode === "badge-empty"
        ? []
        : [
            pendingOnlyChangeset(REVIEW_CHANGESET_ID, 1),
            pendingOnlyChangeset(OTHER_CHANGESET_ID, 1),
          ],
    );
    const history = signal(mode === "nav-empty" ? [] : historyChangesets());
    const fake = createChangesetFakeClient((command) =>
      answerHarness(command, last, log, sheet, pending, history, mode),
    );

    return (
      <View class="flex-1 bg-background">
        <If when={mode === "review" || mode === "history"}>
          <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border">
            <If when={mode === "review"}>
              <Button
                label="Reload applied"
                size="sm"
                testID="changeset-harness-apply"
                onPress={() => {
                  sheet.set(markPendingApplied(sheet()));
                  fake.emit({
                    type: "changeset_changed",
                    project: CHANGESET_PROJECT.id,
                    changeset: REVIEW_CHANGESET_ID,
                  });
                }}
              />
            </If>
            <If when={mode === "history"}>
              <Button
                label="Reload list"
                size="sm"
                testID="change-history-harness-reload"
                onPress={() => reloadHistory(history, fake.emit)}
              />
            </If>
            <Button
              label={last() === "" ? "no-command" : last()}
              size="sm"
              testID={
                mode === "history"
                  ? "change-history-last-command"
                  : "changeset-last-command"
              }
            />
          </View>
        </If>
        <If when={fake.ready()}>
          <HarnessBody mode={mode} client={fake.client} />
        </If>
      </View>
    );
  }

  mount(() => (
    <Window id="changeset-harness">
      <Harness />
    </Window>
  ));
}

function HarnessBody(props: {
  readonly mode: ChangesetHarnessMode;
  readonly client: ReturnType<typeof createChangesetFakeClient>["client"];
}) {
  return (
    <View class="flex-1 min-h-0">
      <If
        when={
          props.mode === "review" ||
          props.mode === "review-shot" ||
          props.mode === "review-import"
        }
      >
        <ChangesetReviewScreen
          client={props.client}
          project={CHANGESET_PROJECT.id}
          changeset={REVIEW_CHANGESET_ID}
        />
      </If>
      <If when={props.mode.startsWith("onboard")}>
        <OnboardingScreen
          client={props.client}
          project={CHANGESET_PROJECT.id}
          now={() => HISTORY_NOW_MS}
        />
      </If>
      <If when={props.mode === "badge" || props.mode === "badge-empty"}>
        <View class="p-4">
          <PendingChangesBadge
            client={props.client}
            projectId={CHANGESET_PROJECT.id}
          />
        </View>
      </If>
      <If when={props.mode === "history" || props.mode === "history-shot"}>
        <ChangeHistoryScreen
          client={props.client}
          project={CHANGESET_PROJECT}
          nowMs={() => HISTORY_NOW_MS}
        />
      </If>
      <If when={props.mode === "nav" || props.mode === "nav-empty"}>
        <ProjectSettingsShell
          client={props.client}
          project={CHANGESET_PROJECT}
          initialSection="history"
        />
      </If>
      <If when={isHistoryMode(props.mode)}>
        <ReviewOverlay client={props.client} />
      </If>
      <If when={props.mode === "topbar"}>
        <TopBar
          screen="workspace"
          status="open"
          detail=""
          showBrand
          devMode={false}
          project={CHANGESET_PROJECT}
          projects={[CHANGESET_PROJECT]}
          client={props.client}
          showQuickSwitcher
          branch={null}
          onGallery={() => undefined}
          onProjects={() => undefined}
          onPanic={() => undefined}
        />
        <ReviewOverlay client={props.client} />
      </If>
    </View>
  );
}

/** Stands in for the workspace: opening a changeset shows the Changes page. */
function ReviewOverlay(props: {
  readonly client: ReturnType<typeof createChangesetFakeClient>["client"];
}) {
  const open = signal(false);
  cleanup(
    bindChangesNavigator({
      project: () => CHANGESET_PROJECT.id,
      show: () => open.set(true),
    }),
  );
  return (
    <If when={open()}>
      <ChangesPage
        client={props.client}
        project={CHANGESET_PROJECT.id}
        onClose={() => open.set(false)}
      />
    </If>
  );
}

function reloadHistory(
  history: {
    (): ChangesetDto[];
    set: (value: ChangesetDto[]) => void;
  },
  emit: ReturnType<typeof createChangesetFakeClient>["emit"],
): void {
  history.set([
    {
      ...historyChangesets()[1]!,
      id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa08",
      reason: "Reloaded applied change",
      created_at: HISTORY_NOW_MS,
    },
    ...history(),
  ]);
  emit({
    type: "changeset_changed",
    project: CHANGESET_PROJECT.id,
    changeset: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa08",
  });
}
