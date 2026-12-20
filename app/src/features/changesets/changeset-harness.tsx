import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { ChangesetDto, Command, CommandOutput } from "../../generated";
import { TopBar } from "../../shell/top-bar";
import { Button } from "../../ui";
import { createChangesetFakeClient, type FakeReply } from "./changeset-fake-client";
import { ChangesetReviewScreen } from "./changeset-review-screen";
import {
  CHANGESET_PROJECT,
  ONBOARD_CHANGESET_ID,
  OTHER_CHANGESET_ID,
  REVIEW_CHANGESET_ID,
  pendingOnlyChangeset,
  reviewChangeset,
  sampleFindings,
} from "./changeset-fixtures";
import { OnboardingScreen } from "./onboarding-screen";
import { PendingChangesBadge } from "./pending-changes-badge";
import { closeChangesetReview, reviewChangesetId } from "./review-route";

export type ChangesetHarnessMode =
  | "review"
  | "review-shot"
  | "onboard"
  | "onboard-fail"
  | "badge"
  | "badge-empty"
  | "topbar";

type SheetBox = {
  (): ChangesetDto;
  set: (value: ChangesetDto) => void;
};

/**
 * Fake-daemon harness for review, onboarding and the pending-changes badge.
 */
export function mountChangesetHarness(mode: ChangesetHarnessMode): void {
  function Harness() {
    const last = signal("");
    const sheet = signal(reviewChangeset());
    const pending = signal(
      mode === "badge-empty"
        ? []
        : [
            pendingOnlyChangeset(REVIEW_CHANGESET_ID, 1),
            pendingOnlyChangeset(OTHER_CHANGESET_ID, 1),
          ],
    );
    const fake = createChangesetFakeClient((command) =>
      answer(command, last, sheet, pending, mode),
    );

    return (
      <View class="flex-1 bg-background">
        <If when={mode === "review"}>
          <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border">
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
            <Button
              label={last() === "" ? "no-command" : last()}
              size="sm"
              testID="changeset-last-command"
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
      <If when={props.mode === "review" || props.mode === "review-shot"}>
        <ChangesetReviewScreen
          client={props.client}
          project={CHANGESET_PROJECT.id}
          changeset={REVIEW_CHANGESET_ID}
        />
      </If>
      <If when={props.mode === "onboard" || props.mode === "onboard-fail"}>
        <OnboardingScreen
          client={props.client}
          project={CHANGESET_PROJECT.id}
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
      <If when={props.mode === "topbar"}>
        <TopBar
          screen="workspace"
          status="open"
          detail=""
          showBrand
          devMode={false}
          showProjects
          project={CHANGESET_PROJECT}
          projects={[CHANGESET_PROJECT]}
          client={props.client}
          showQuickSwitcher
          branch={null}
          onProviders={() => undefined}
          onSettings={() => undefined}
          onGallery={() => undefined}
          onProjects={() => undefined}
          onPanic={() => undefined}
        />
        <If when={reviewChangesetId()}>
          {(id) => (
            <ChangesetReviewScreen
              client={props.client}
              project={CHANGESET_PROJECT.id}
              changeset={id()}
              onClose={() => closeChangesetReview()}
            />
          )}
        </If>
      </If>
    </View>
  );
}

function answer(
  command: Command,
  last: { set: (value: string) => void },
  sheet: SheetBox,
  pending: { (): ChangesetDto[] },
  mode: ChangesetHarnessMode,
): FakeReply {
  last.set(JSON.stringify(command));
  if (command.type === "get_changeset") {
    const id =
      command.id === ONBOARD_CHANGESET_ID ? ONBOARD_CHANGESET_ID : sheet().id;
    return {
      ok: {
        type: "changeset",
        changeset:
          command.id === ONBOARD_CHANGESET_ID
            ? reviewChangeset({ id })
            : sheet(),
      },
    };
  }
  if (command.type === "list_changesets") {
    const rows =
      mode === "badge" || mode === "badge-empty" || mode === "topbar"
        ? pending()
        : [];
    return { ok: { type: "changesets", changesets: rows } };
  }
  if (command.type === "approve_change") {
    const next = {
      ...markPendingApplied(sheet(), command.index),
      reason: JSON.stringify(command),
    };
    sheet.set(next);
    return { ok: { type: "changeset", changeset: next } };
  }
  if (command.type === "onboard_project") {
    if (mode === "onboard-fail") {
      return { fail: "scan failed" };
    }
    return { ok: { type: "onboarding", findings: sampleFindings() } };
  }
  if (command.type === "get_autonomy") {
    return autonomyOk();
  }
  if (command.type === "send_to_coordinator") {
    return { ok: { type: "done" } };
  }
  return { ok: { type: "changeset", changeset: sheet() } };
}

function markPendingApplied(
  sheet: ChangesetDto,
  index?: number,
): ChangesetDto {
  return {
    ...sheet,
    items: sheet.items.map((item) => {
      if (item.status !== "pending") {
        return item;
      }
      if (index != null && item.index !== index) {
        return item;
      }
      return { ...item, status: "applied", has_undo: true };
    }),
  };
}

function autonomyOk(): { ok: CommandOutput } {
  return {
    ok: {
      type: "autonomy",
      policy: { mode: "semi", max_consecutive_failures: 3, budget: {} },
      state: { kind: "running", since: 1 },
      tokens_used: 0,
      minutes_used: 0,
    },
  };
}
