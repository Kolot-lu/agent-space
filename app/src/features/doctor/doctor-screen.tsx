import { Scroll, Text, View } from "nsh";
import type { DoctorReport } from "../../generated";
import { Badge, Button, EmptyState, Panel } from "../../ui";
import { DoctorRow, providerRowProps, toolRowProps } from "./doctor-row";
import { isProviderReady, isToolReady } from "./status";

export type DoctorScreenProps = {
  /** Live or mocked doctor payload; null while loading. */
  readonly report: DoctorReport | null;
  /** Daemon / request failure — EmptyState instead of the table. */
  readonly error?: string | null;
  /** True while a doctor request is in flight. */
  readonly loading?: boolean;
  readonly onRecheck?: () => void;
  readonly onContinue?: () => void;
  /** Injected for tests; defaults to Clipboard.writeText inside rows. */
  readonly writeClipboard?: (text: string) => Promise<"written" | "failed" | "requested">;
};

/**
 * First-run / Doctor screen: provider + tool checklist with copyable fixes.
 */
export function DoctorScreen(props: DoctorScreenProps) {
  const error = props.error ?? null;
  const loading = props.loading === true;
  const report = props.report;
  const readyProviders =
    report == null ? 0 : report.providers.filter((check) => isProviderReady(check)).length;
  const totalProviders = report == null ? 0 : report.providers.length;
  const gitReady =
    report == null ? false : report.tools.some((check) => check.name === "git" && isToolReady(check));
  const canContinue = readyProviders > 0 && gitReady;

  return (
    <View testID="doctor-root" class="flex-1 bg-background">
      <Scroll class="flex-1" contentClass="items-center px-6 py-10">
        <View class="w-full max-w-[860px] gap-5">
          <View class="flex-row items-center gap-3.5">
            <View
              class="size-14 rounded-[13px] bg-foreground items-center justify-center"
              accessibilityLabel="Kolot Agent Space"
            >
              <Text class="text-[22px] font-semibold text-background">K</Text>
            </View>
            <View class="flex-1 gap-1 min-w-0">
              <Text
                testID="doctor-title"
                class="text-[20px] leading-[26px] font-semibold text-foreground"
              >
                Welcome to Kolot Agent Space
              </Text>
              <Text class="text-[13px] leading-[18px] text-muted-foreground">
                We checked this machine for AI coding CLIs and git. You need at least one working
                provider to continue.
              </Text>
            </View>
          </View>

          <If when={error != null && error !== ""}>
            <Panel class="min-h-[220px]">
              <EmptyState
                testID="doctor-error"
                title="Daemon unreachable"
                description={error ?? undefined}
                action={
                  <Button
                    label="Re-check"
                    variant="primary"
                    testID="doctor-recheck"
                    onPress={props.onRecheck}
                  />
                }
              />
            </Panel>
          </If>

          <If when={error == null || error === ""}>
            <Panel testID="doctor-panel" class="overflow-hidden">
              <View class="flex-row items-center gap-2.5 px-3.5 py-3 border-b border-border">
                <Text class="text-[15px] leading-[20px] font-semibold text-foreground flex-1">
                  Doctor
                </Text>
                <If when={loading}>
                  <Text testID="doctor-loading" class="text-[12px] text-muted-foreground">
                    Checking…
                  </Text>
                </If>
                <Button
                  label="Re-check"
                  size="sm"
                  testID="doctor-recheck"
                  onPress={props.onRecheck}
                  disabled={loading}
                  busy={loading}
                />
              </View>

              <If when={report == null && loading}>
                <EmptyState
                  testID="doctor-loading-state"
                  title="Running Doctor"
                  description="Asking the daemon for provider and git status."
                />
              </If>

              <If when={report == null && !loading}>
                <EmptyState
                  testID="doctor-empty"
                  title="No Doctor report yet"
                  description="Press Re-check to probe providers and git on this machine."
                  action={
                    <Button
                      label="Re-check"
                      variant="primary"
                      testID="doctor-empty-recheck"
                      onPress={props.onRecheck}
                    />
                  }
                />
              </If>

              <If when={report != null}>
                <View testID="doctor-table-header" class="flex-row items-center gap-3 px-3 py-2 border-b border-border">
                  <Text class="w-[22%] text-[11px] font-semibold uppercase tracking-wider text-fg-3">
                    Tool
                  </Text>
                  <Text class="w-[12%] text-[11px] font-semibold uppercase tracking-wider text-fg-3">
                    Installed
                  </Text>
                  <Text class="w-[12%] text-[11px] font-semibold uppercase tracking-wider text-fg-3">
                    Signed in
                  </Text>
                  <Text class="w-[12%] text-[11px] font-semibold uppercase tracking-wider text-fg-3">
                    Version
                  </Text>
                  <Text class="flex-1 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
                    Fix
                  </Text>
                </View>
                <Each of={report!.providers}>
                  {(check) => (
                    <DoctorRow
                      {...providerRowProps(check())}
                      writeClipboard={props.writeClipboard}
                    />
                  )}
                </Each>
                <Each of={report!.tools}>
                  {(check) => (
                    <DoctorRow {...toolRowProps(check())} writeClipboard={props.writeClipboard} />
                  )}
                </Each>
              </If>
            </Panel>
          </If>

          <If when={report != null && (error == null || error === "")}>
            <View class="flex-row items-center gap-3 flex-wrap">
              <Badge
                status={readyProviders > 0 ? "done" : "failed"}
                label={`${readyProviders} of ${totalProviders} providers ready`}
                testID="doctor-providers-summary"
              />
              <Badge
                status={gitReady ? "done" : "failed"}
                label={gitReady ? "git found" : "git missing"}
                testID="doctor-git-summary"
              />
              <Text class="text-[12px] text-fg-3 flex-1 min-w-[160px]">
                Doctor stays available; re-run it any time.
              </Text>
              <Button
                label="Continue"
                variant="primary"
                testID="doctor-continue"
                disabled={!canContinue}
                onPress={props.onContinue}
              />
            </View>
          </If>
        </View>
      </Scroll>
    </View>
  );
}
