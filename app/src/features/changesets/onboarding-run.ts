import { signal } from "nsh";
import {
  errorMessage,
  getOnboardingFindings,
  getOnboardingStatus,
  onboardProject,
  type DaemonClient,
} from "../../api";
import type { ChangesetId, OnboardingFindingsDto, ProjectId } from "../../generated";

export type OnboardingRunHost = {
  readonly client: () => DaemonClient;
  readonly project: () => ProjectId;
  readonly now?: () => number;
};

/**
 * Onboarding screen state: the latest stored run, or a new scan on request.
 * Opening never starts a scan; "Run again" / "Start scan" does.
 */
export function createOnboardingRun(host: OnboardingRunHost) {
  const now = host.now ?? (() => Date.now());
  const loading = signal(true);
  const scanning = signal(false);
  const findings = signal<OnboardingFindingsDto | null>(null);
  const reviewId = signal<ChangesetId | null>(null);
  const ranAtMs = signal<number | null>(null);
  const error = signal<string | null>(null);

  async function loadLatest(): Promise<void> {
    loading.set(true);
    error.set(null);
    try {
      const last = await getOnboardingStatus(host.client(), host.project());
      if (last != null) {
        const stored = await getOnboardingFindings(
          host.client(),
          host.project(),
          last.changeset,
        );
        findings.set(stored);
        ranAtMs.set(last.ran_at_ms);
        reviewId.set(last.changeset);
      }
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      loading.set(false);
    }
  }

  async function start(): Promise<void> {
    scanning.set(true);
    error.set(null);
    try {
      const next = await onboardProject(host.client(), host.project());
      findings.set(next);
      ranAtMs.set(now());
      reviewId.set(next.id);
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      scanning.set(false);
    }
  }

  return { loading, scanning, findings, reviewId, ranAtMs, error, loadLatest, start, now };
}

export type OnboardingRun = ReturnType<typeof createOnboardingRun>;
