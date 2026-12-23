import { Scroll, Text, View, signal } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { DoctorReport, ProviderInfo, ProviderSetupStatus } from "../../generated";
import {
  AppIconTile,
  Button,
  EmptyState,
  PRODUCT_NAME,
  Panel,
  displayNameOf,
} from "../../ui";
import { DaemonMissing, DoctorScreen } from "../doctor";
import { ApiKeySheet } from "./api-key-sheet";
import {
  providersAllowContinue,
  readyProviderCount,
} from "./card-state";
import { GitToolRow } from "./git-tool-row";
import { ProviderCard } from "./provider-card";
import {
  COMING_SOON_PROVIDER_IDS,
  SETUP_PROVIDER_IDS,
  providerMeta,
} from "./provider-meta";
import type { ProviderAction, ProviderSetupStore } from "./store";

export type ProvidersScreenProps = {
  readonly store: ProviderSetupStore;
  readonly catalog?: readonly ProviderInfo[];
  readonly doctorReport?: DoctorReport | null;
  readonly doctorError?: string | null;
  /** Install command when the daemon program was not found; shows the install card instead of setup. */
  readonly daemonMissing?: string | null;
  readonly doctorLoading?: boolean;
  readonly onContinue?: () => void;
  readonly onManage?: () => void;
  readonly onRecheckDoctor?: () => void;
  /** Starts the daemon again (the install card's Retry). */
  readonly onRetryDaemon?: () => void;
  readonly writeClipboard?: (text: string) => Promise<"written" | "failed" | "requested">;
};

/**
 * First-run “Connect an AI provider” screen with setup cards and Developer details.
 */
export function ProvidersScreen(props: ProvidersScreenProps) {
  const showDoctor = signal(false);
  const apiKeyProvider = signal<string | null>(null);
  const store = props.store;
  const missing = (): boolean => props.daemonMissing != null;

  function statuses(): ProviderSetupStatus[] {
    return store.statuses() ?? [];
  }

  function setupCards(): ProviderSetupStatus[] {
    const byId = new Map(statuses().map((row) => [row.provider, row]));
    return SETUP_PROVIDER_IDS.map((id) => {
      const existing = byId.get(id);
      if (existing != null) {
        return existing;
      }
      return { provider: id, state: "not_installed", found: [] };
    });
  }

  function gitTool() {
    const report = props.doctorReport ?? null;
    if (report == null) {
      return null;
    }
    return report.tools.find((tool) => tool.name === "git") ?? null;
  }

  function nameOf(id: string): string {
    if (props.catalog != null && props.catalog.length > 0) {
      return displayNameOf(id, props.catalog);
    }
    return providerMeta(id).displayName;
  }

  function busyOf(id: string): boolean {
    return store.busy()[id] != null;
  }

  function canContinue(): boolean {
    return providersAllowContinue(store.statuses());
  }

  function readyLabel(): string {
    const list = statuses();
    if (store.loading() && list.length === 0) {
      return "Checking…";
    }
    const ready = readyProviderCount(list.filter((row) => SETUP_PROVIDER_IDS.includes(row.provider)));
    return `${ready} of ${SETUP_PROVIDER_IDS.length} ready`;
  }

  async function saveApiKey(key: string): Promise<void> {
    const provider = apiKeyProvider();
    if (provider == null) {
      return;
    }
    const result = await store.setApiKey(provider, key);
    if (result != null) {
      apiKeyProvider.set(null);
    }
  }

  function primaryFix(status: ProviderSetupStatus): void {
    if (status.state === "problem") {
      void store.signIn(status.provider);
    }
  }

  return (
    <View testID="providers-root" class="flex-1 bg-background">
      <If when={missing()}>
        <DaemonMissing
          command={props.daemonMissing ?? ""}
          onRetry={props.onRetryDaemon}
          writeClipboard={props.writeClipboard}
        />
      </If>
      <If when={!missing() && showDoctor()}>
        <View class="flex-1">
          <View class="px-6 pt-4">
            <Button
              label="Back to providers"
              variant="ghost"
              size="sm"
              testID="providers-back-from-doctor"
              onPress={() => showDoctor.set(false)}
              class="self-start"
            />
          </View>
          <DoctorScreen
            report={props.doctorReport ?? null}
            providers={props.catalog}
            error={props.doctorError}
            loading={props.doctorLoading}
            onRecheck={props.onRecheckDoctor}
            writeClipboard={props.writeClipboard}
          />
        </View>
      </If>

      <If when={!missing() && !showDoctor()}>
        <Scroll class="flex-1" contentClass="items-center px-6 py-10">
          <View class="w-full max-w-[980px] gap-5">
            <View class="flex-row items-center gap-3.5">
              <AppIconTile testID="providers-app-icon" />
              <View class="flex-1 gap-1 min-w-0">
                <Text
                  testID="providers-welcome"
                  class="text-[20px] leading-[26px] font-semibold text-foreground"
                >
                  {`Welcome to ${PRODUCT_NAME}`}
                </Text>
                <Text class="text-[13px] leading-[18px] text-muted-foreground">
                  {`${PRODUCT_NAME} runs AI coding agents for you. Connect one AI provider to start; it can use the subscription you already have.`}
                </Text>
              </View>
            </View>

            <If when={store.error() != null && store.error() !== ""}>
              <Panel class="min-h-[180px]">
                <EmptyState
                  testID="providers-error"
                  title="Could not load providers"
                  description={store.error() ?? undefined}
                />
              </Panel>
            </If>

            <View class="gap-3">
              <View class="flex-row items-baseline gap-2.5">
                <Text
                  testID="providers-title"
                  class="flex-1 text-[16px] leading-[22px] font-semibold text-foreground"
                >
                  Connect an AI provider
                </Text>
                <Text testID="providers-ready-label" class="text-[12px] text-fg-3">
                  {readyLabel()}
                </Text>
              </View>

              <View class="flex-row flex-wrap gap-3">
                <Each of={setupCards()}>
                  {(status) => (
                    <View class="flex-1 min-w-[280px] max-w-[480px]">
                      <ProviderCard
                        status={status()}
                        displayName={nameOf(status().provider)}
                        busy={busyOf(status().provider)}
                        testID={`provider-card-${status().provider}`}
                        onInstall={() => void store.install(status().provider)}
                        onCancelInstall={() => void store.cancelInstall(status().provider)}
                        onUseBinary={(path) => void store.useBinary(status().provider, path)}
                        onSignIn={() => void store.signIn(status().provider)}
                        onApiKey={() => apiKeyProvider.set(status().provider)}
                        onReopen={() => void store.signInReopen(status().provider)}
                        onCancelSignIn={() => void store.signInCancel(status().provider)}
                        onManage={props.onManage}
                        onFix={() => primaryFix(status())}
                        writeClipboard={props.writeClipboard}
                      />
                    </View>
                  )}
                </Each>
              </View>

              <View class="flex-row items-baseline gap-2 mt-1">
                <Text class="flex-1 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
                  Coming soon
                </Text>
                <Text class="text-[12px] text-fg-3">
                  Visible so you know what's next; not available yet.
                </Text>
              </View>
              <View class="flex-row flex-wrap gap-2 items-stretch">
                <Each of={[...COMING_SOON_PROVIDER_IDS]}>
                  {(id) => (
                    <View class="w-[18%] min-w-[168px] grow self-stretch">
                      <ProviderCard
                        status={{ provider: id(), state: "not_installed", found: [] }}
                        displayName={nameOf(id())}
                        comingSoon
                        testID={`provider-soon-${id()}`}
                      />
                    </View>
                  )}
                </Each>
              </View>
            </View>

            <View class="gap-3">
              <View class="flex-row items-baseline gap-2.5">
                <Text class="flex-1 text-[16px] leading-[22px] font-semibold text-foreground">
                  Tools
                </Text>
                <Text class="text-[12px] text-fg-3">Needed only for projects that use git</Text>
              </View>
              <View class="flex-row flex-wrap gap-3">
                <View class="flex-1 min-w-[280px] max-w-[480px]">
                  <GitToolRow tool={gitTool()} />
                </View>
                <Panel class="flex-1 min-w-[280px] max-w-[480px] p-3.5 gap-2 border-dashed">
                  <Text class="text-[13px] font-semibold text-foreground">No terminal needed</Text>
                  <Text class="text-[13px] leading-[18px] text-muted-foreground">
                    Everything here installs and signs in from this window. Versions, paths and the
                    commands we run are in Developer details.
                  </Text>
                  <NshButton
                    testID="providers-developer-details"
                    accessibilityLabel="Developer details"
                    onPress={() => showDoctor.set(true)}
                    class="self-start py-0.5"
                  >
                    <Text class="text-[13px] leading-[18px] text-primary underline">
                      Developer details
                    </Text>
                  </NshButton>
                </Panel>
              </View>
            </View>

            <View class="flex-row items-center gap-3 flex-wrap">
              <Text class="flex-1 min-w-[200px] text-[13px] text-muted-foreground">
                You need at least one provider. You can add more later in Settings.
              </Text>
              <Button
                label="Continue"
                variant="primary"
                testID="providers-continue"
                onPress={props.onContinue}
                disabled={!canContinue()}
              />
            </View>
          </View>
        </Scroll>
      </If>

      <ApiKeySheet
        open={apiKeyProvider() != null}
        provider={apiKeyProvider()}
        error={apiKeyProvider() != null ? store.actionError()[apiKeyProvider()!] : null}
        busy={
          apiKeyProvider() != null &&
          store.busy()[apiKeyProvider()!] === ("set_api_key" satisfies ProviderAction)
        }
        onClose={() => apiKeyProvider.set(null)}
        onSave={(key) => void saveApiKey(key)}
      />
    </View>
  );
}
