import { Scroll, Text, View } from "nsh";
import type { DaemonClient } from "../../api";
import type { ProjectId } from "../../generated";
import { Button, LoadingIndicator } from "../../ui";
import { formatRelativeTime } from "../memory";
import { ChangesetReviewScreen } from "./changeset-review-screen";
import { OnboardingDetectors } from "./onboarding-detectors";
import { OnboardingFiles } from "./onboarding-files";
import { createOnboardingRun, type OnboardingRun } from "./onboarding-run";
import { detectorRows } from "./onboarding-summary";

export type OnboardingScreenProps = {
  readonly client: DaemonClient;
  readonly project: ProjectId;
  readonly onClose?: () => void;
  /** Clock for "Last run"; defaults to `Date.now`. */
  readonly now?: () => number;
};

/**
 * Latest onboarding run (findings + review) with "Run again"; a start state when it never ran.
 */
export function OnboardingScreen(props: OnboardingScreenProps) {
  const run = createOnboardingRun({
    client: () => props.client,
    project: () => props.project,
    now: props.now,
  });
  void run.loadLatest();

  return (
    <View testID="onboarding-root" class="flex-1 min-w-0 bg-background">
      <If when={run.loading()}>
        <View class="px-6 py-5">
          <LoadingIndicator testID="onboarding-loading" label="Loading onboarding" />
        </View>
      </If>
      <If when={!run.loading()}>
        <If when={run.reviewId()} else={<StartState run={run} onClose={props.onClose} />}>
          {(id) => (
            <ChangesetReviewScreen
              client={props.client}
              project={props.project}
              changeset={id()}
              onClose={props.onClose}
              header={
                <View class="gap-3 pb-3">
                  <LastRunBar run={run} />
                  <OnboardingDetectors rows={detectorRows(run.findings(), false)} />
                  <OnboardingFiles findings={run.findings()} />
                </View>
              }
            />
          )}
        </If>
      </If>
    </View>
  );
}

function LastRunBar(props: { readonly run: OnboardingRun }) {
  const run = props.run;
  const label = () => {
    const at = run.ranAtMs();
    return at == null ? "Last run: unknown" : `Last run: ${formatRelativeTime(at, run.now())}`;
  };
  return (
    <View class="flex-row flex-wrap items-center gap-3">
      <View class="flex-1 min-w-[240px] gap-0.5">
        <Text class="text-[20px] leading-[26px] font-semibold text-foreground">
          Onboarding
        </Text>
        <Text testID="onboarding-last-run" class="text-[13px] leading-[18px] text-muted-foreground">
          {label()}
        </Text>
      </View>
      <Button
        label={run.scanning() ? "Scanning…" : "Run again"}
        icon="refresh"
        size="sm"
        disabled={run.scanning()}
        busy={run.scanning()}
        testID="onboarding-run-again"
        onPress={() => void run.start()}
      />
      <ErrorLine run={run} />
    </View>
  );
}

function StartState(props: { readonly run: OnboardingRun; readonly onClose?: () => void }) {
  const run = props.run;
  return (
    <Scroll class="flex-1" contentClass="px-6 py-5">
      <View class="w-full max-w-[860px] gap-3">
        <View class="gap-1">
          <Text class="text-[20px] leading-[26px] font-semibold text-foreground">
            Onboard this project
          </Text>
          <Text class="text-[13px] leading-[18px] text-muted-foreground">
            The scan reads what is already there. Nothing sensitive is applied without you.
          </Text>
        </View>
        <OnboardingDetectors rows={detectorRows(run.findings(), run.scanning())} />
        <ErrorLine run={run} />
        <View class="flex-row gap-2">
          <Button
            label={run.scanning() ? "Scanning…" : "Start scan"}
            variant="primary"
            disabled={run.scanning()}
            busy={run.scanning()}
            testID="onboarding-start"
            onPress={() => void run.start()}
          />
          <If when={props.onClose != null}>
            <Button
              label="Cancel"
              variant="ghost"
              testID="onboarding-cancel"
              onPress={() => props.onClose?.()}
            />
          </If>
        </View>
      </View>
    </Scroll>
  );
}

function ErrorLine(props: { readonly run: OnboardingRun }) {
  return (
    <If when={props.run.error() != null && props.run.error() !== ""}>
      <Text testID="onboarding-error" class="text-[13px] text-destructive">
        {props.run.error()}
      </Text>
    </If>
  );
}
