import { Scroll, Text, View } from "nsh";
import { visibleProviders } from "../../dev-mode";
import type { DoctorReport, ProviderCheck, ProviderInfo } from "../../generated";
import {
  AppIconTile,
  Badge,
  Button,
  EmptyState,
  LoadingIndicator,
  PRODUCT_NAME,
  Panel,
  displayNameOf,
} from "../../ui";
import { DoctorRow, providerRowProps, toolRowProps } from "./doctor-row";
import { doctorAllowsContinue, isProviderReady, isToolReady } from "./status";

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
  /** Catalog rows for display names; ids are used when omitted. */
  readonly providers?: readonly ProviderInfo[];
  /** `diagnostics`: the Settings page (own heading, no welcome text or Continue). */
  readonly variant?: "welcome" | "diagnostics";
};

/**
 * Diagnostics table (Settings › Diagnostics / Developer details): provider + tool checklist.
 */
export function DoctorScreen(props: DoctorScreenProps) {
  function errorText(): string | null {
    const value = props.error ?? null;
    if (value == null || value === "") {
      return null;
    }
    return value;
  }
  function loading(): boolean {
    return props.loading === true;
  }
  function report(): DoctorReport | null {
    return props.report;
  }
  function listedProviders(): ProviderCheck[] {
    const current = report();
    if (current == null) {
      return [];
    }
    return visibleProviders(
      current.providers.map((check) => ({ id: check.provider, check })),
    ).map((row) => row.check);
  }
  function readyProviders(): number {
    return listedProviders().filter((check) => isProviderReady(check)).length;
  }
  function totalProviders(): number {
    return listedProviders().length;
  }
  function gitReady(): boolean {
    const current = report();
    if (current == null) {
      return false;
    }
    return current.tools.some((check) => check.name === "git" && isToolReady(check));
  }
  function canContinue(): boolean {
    return doctorAllowsContinue(report());
  }
  const diagnostics = (): boolean => props.variant === "diagnostics";
  function title(): string {
    return diagnostics() ? "Diagnostics" : `Welcome to ${PRODUCT_NAME}`;
  }
  function subtitle(): string {
    if (diagnostics()) {
      return "Developer details: what we found on this computer, versions, paths and the commands we run. You don't need this page to use Kolot Agent Space; set up providers on the Providers page.";
    }
    if (loading() && report() == null) {
      return "Checking this machine for AI coding CLIs and git. You need at least one working provider to continue.";
    }
    return "We checked this machine for AI coding CLIs and git. You need at least one working provider to continue.";
  }

  return (
    <View testID="doctor-root" class="flex-1 bg-background">
      <Scroll class="flex-1" contentClass="items-center px-6 py-10">
        <View class="w-full max-w-[860px] gap-5">
          <View class="flex-row items-center gap-3.5">
            <If when={!diagnostics()}>
              <AppIconTile testID="doctor-app-icon" />
            </If>
            <View class="flex-1 gap-1 min-w-0">
              <Text
                testID="doctor-title"
                class="text-[20px] leading-[26px] font-semibold text-foreground"
              >
                {title()}
              </Text>
              <Text
                testID="doctor-subtitle"
                class="text-[13px] leading-[18px] text-muted-foreground"
              >
                {subtitle()}
              </Text>
            </View>
          </View>

          <If when={errorText() != null}>
            <Panel class="min-h-[220px]">
              <EmptyState
                testID="doctor-error"
                title="Daemon unreachable"
                description={errorText() ?? undefined}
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

          <If when={errorText() == null}>
            <Panel testID="doctor-panel" class="overflow-hidden">
              <View class="flex-row items-center gap-2.5 px-3.5 py-3 border-b border-border">
                <Text class="text-[15px] leading-[20px] font-semibold text-foreground flex-1">
                  Providers
                </Text>
                <If when={loading()}>
                  <LoadingIndicator testID="doctor-loading" label="Checking…" />
                </If>
                <Button
                  label="Re-check"
                  size="sm"
                  testID="doctor-recheck"
                  onPress={props.onRecheck}
                  disabled={loading()}
                  busy={loading()}
                />
              </View>

              <If when={report() == null && loading()}>
                <View testID="doctor-loading-state" class="px-3.5 py-8">
                  <LoadingIndicator label="Checking providers" />
                </View>
              </If>

              <If when={report() == null && !loading()}>
                <EmptyState
                  testID="doctor-empty"
                  title="No providers report yet"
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

              <If when={report()}>
                {(current) => (
                  <DoctorTable
                    report={current()}
                    providers={props.providers ?? []}
                    writeClipboard={props.writeClipboard}
                  />
                )}
              </If>
            </Panel>
          </If>

          <If when={report() != null && errorText() == null}>
            <View class="flex-row items-center gap-3 flex-wrap">
              <Badge
                status={readyProviders() > 0 ? "done" : "failed"}
                label={`${readyProviders()} of ${totalProviders()} providers ready`}
                testID="doctor-providers-summary"
              />
              <Badge
                status={gitReady() ? "done" : "failed"}
                label={gitReady() ? "git found" : "git missing"}
                testID="doctor-git-summary"
              />
              <Text class="text-[12px] text-fg-3 flex-1 min-w-[160px]">
                Providers stays available; re-run it any time.
              </Text>
              <If when={canContinue() && props.onContinue != null && !diagnostics()}>
                <Button
                  label="Continue"
                  variant="primary"
                  testID="doctor-continue"
                  onPress={props.onContinue}
                />
              </If>
            </View>
          </If>
        </View>
      </Scroll>
    </View>
  );
}

function DoctorTable(props: {
  readonly report: DoctorReport;
  readonly providers: readonly ProviderInfo[];
  readonly writeClipboard?: DoctorScreenProps["writeClipboard"];
}) {
  const providerRows = (): ProviderCheck[] =>
    visibleProviders(
      props.report.providers.map((check) => ({ id: check.provider, check })),
    ).map((row) => row.check);
  return (
    <>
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
      <Each of={providerRows()}>
        {(check) => (
          <DoctorRow
            {...providerRowProps(
              check(),
              displayNameOf(check().provider, props.providers),
            )}
            writeClipboard={props.writeClipboard}
          />
        )}
      </Each>
      <Each of={props.report.tools}>
        {(check) => (
          <DoctorRow {...toolRowProps(check())} writeClipboard={props.writeClipboard} />
        )}
      </Each>
    </>
  );
}
