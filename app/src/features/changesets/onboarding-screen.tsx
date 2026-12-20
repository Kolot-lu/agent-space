import { Scroll, Text, View, effect, signal } from "nsh";
import {
  errorMessage,
  onboardProject,
  type DaemonClient,
} from "../../api";
import type { ChangesetId, OnboardingFindingsDto, ProjectId } from "../../generated";
import { Button } from "../../ui";
import { ChangesetReviewScreen } from "./changeset-review-screen";
import { OnboardingDetectors } from "./onboarding-detectors";
import { detectorRows } from "./onboarding-summary";

export type OnboardingScreenProps = {
  readonly client: DaemonClient;
  readonly project: ProjectId;
  readonly onClose?: () => void;
};

/**
 * Runs the deterministic onboarding scan, shows detector results, then review.
 */
export function OnboardingScreen(props: OnboardingScreenProps) {
  const scanning = signal(false);
  const findings = signal<OnboardingFindingsDto | null>(null);
  const reviewId = signal<ChangesetId | null>(null);
  const error = signal<string | null>(null);

  async function start(): Promise<void> {
    scanning.set(true);
    error.set(null);
    findings.set(null);
    reviewId.set(null);
    try {
      const next = await onboardProject(props.client, props.project);
      findings.set(next);
      reviewId.set(next.id);
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      scanning.set(false);
    }
  }

  effect(() => {
    props.project;
    void start();
  });

  return (
    <View testID="onboarding-root" class="flex-1 min-w-0 bg-background">
      <If
        when={reviewId()}
        else={
          <Scroll class="flex-1" contentClass="px-6 py-5">
            <View class="w-full max-w-[860px] gap-3">
              <View class="gap-1">
                <Text class="text-[20px] leading-[26px] font-semibold text-foreground">
                  Onboard this project
                </Text>
                <Text class="text-[13px] leading-[18px] text-muted-foreground">
                  The scan reads what is already there. Nothing sensitive is
                  applied without you.
                </Text>
              </View>
              <OnboardingDetectors
                rows={detectorRows(findings(), scanning())}
              />
              <If when={error() != null && error() !== ""}>
                <Text
                  testID="onboarding-error"
                  class="text-[13px] text-destructive"
                >
                  {error()}
                </Text>
              </If>
              <View class="flex-row gap-2">
                <Button
                  label={scanning() ? "Scanning…" : "Start scan"}
                  variant="primary"
                  disabled={scanning()}
                  busy={scanning()}
                  testID="onboarding-start"
                  onPress={() => void start()}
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
        }
      >
        {(id) => (
          <View class="flex-1 min-h-0">
            <View class="px-6 pt-5">
              <View class="w-full max-w-[860px]">
                <OnboardingDetectors
                  rows={detectorRows(findings(), false)}
                />
              </View>
            </View>
            <ChangesetReviewScreen
              client={props.client}
              project={props.project}
              changeset={id()}
              onClose={props.onClose}
            />
          </View>
        )}
      </If>
    </View>
  );
}
