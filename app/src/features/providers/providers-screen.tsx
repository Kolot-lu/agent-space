import { Scroll, Text, View, signal } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { DoctorReport, ProviderInfo, ProviderSetupStatus } from "../../generated";
import { Button, EmptyState, Panel } from "../../ui";
import { DaemonMissing, DoctorScreen } from "../doctor";
import { StoreApiKeySheet } from "./store-api-key-sheet";
import {
  providersAllowContinue,
  readyProviderCount,
} from "./card-state";
import { GitCard } from "./git-card";
import type { GitSetupStore } from "./git-store";
import { ProvidersPageHeading, WelcomeHeading } from "./providers-heading";
import { ProviderCard } from "./provider-card";
import { updateNoticeText } from "./update-notice";
import {
  comingSoonProviderIds,
  providerNameOf,
  setupCardStatuses,
  storeCardActions,
} from "./provider-lists";
import type { ProviderSetupStore } from "./store";

export type ProvidersScreenProps = {
  readonly store: ProviderSetupStore;
  /** Git detection, install and commit identity for the git card. */
  readonly gitSetup: GitSetupStore;
  readonly catalog?: readonly ProviderInfo[];
  readonly doctorReport?: DoctorReport | null;
  readonly doctorError?: string | null;
  /** Install command when the daemon program was not found; shows the install card instead of setup. */
  readonly daemonMissing?: string | null;
  readonly doctorLoading?: boolean;
  readonly onContinue?: () => void;
  /** Welcome variant: a ready card's Manage button (opens Settings › Providers). */
  readonly onManage?: () => void;
  readonly onRecheckDoctor?: () => void;
  /** Starts the daemon again (the install card's Retry). */
  readonly onRetryDaemon?: () => void;
  readonly writeClipboard?: (text: string) => Promise<"written" | "failed" | "requested">;
  /** `welcome`: first run with Continue (default). `page`: the Providers page in the app shell. */
  readonly variant?: "welcome" | "page";
  /** Page variant: opens Diagnostics (Settings › Diagnostics) instead of the in-page report. */
  readonly onDiagnostics?: () => void;
};

/**
 * First-run “Connect an AI provider” screen, or the Providers page: setup cards, tools, coming soon.
 */
export function ProvidersScreen(props: ProvidersScreenProps) {
  const showDoctor = signal(false);
  const apiKeyProvider = signal<string | null>(null);
  const store = props.store;
  const missing = (): boolean => props.daemonMissing != null;
  const isPage = (): boolean => props.variant === "page";

  function statuses(): ProviderSetupStatus[] {
    return store.statuses() ?? [];
  }

  function setupCards(): ProviderSetupStatus[] {
    return setupCardStatuses(props.catalog, statuses());
  }

  const nameOf = (id: string): string => providerNameOf(id, props.catalog);

  function openDiagnostics(): void {
    if (props.onDiagnostics != null) {
      props.onDiagnostics();
    } else {
      showDoctor.set(true);
    }
  }

  function canContinue(): boolean {
    return providersAllowContinue(store.statuses());
  }

  function readyLabel(): string {
    const list = statuses();
    if (store.loading() && list.length === 0) {
      return "Checking…";
    }
    const cards = setupCards();
    return `${readyProviderCount(cards)} of ${cards.length} ready`;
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
        <Scroll
          class="flex-1"
          contentClass={isPage() ? "px-6 pt-5 pb-6" : "items-center px-6 py-10"}
        >
          <View class={isPage() ? "w-full max-w-[1100px] gap-4" : "w-full max-w-[980px] gap-5"}>
            <If
              when={isPage()}
              else={<WelcomeHeading />}
            >
              <ProvidersPageHeading onDiagnostics={openDiagnostics} />
            </If>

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
                  {isPage() ? "AI providers" : "Connect an AI provider"}
                </Text>
                <Text testID="providers-ready-label" class="text-[12px] text-fg-3">
                  {readyLabel()}
                </Text>
              </View>

              <View class="flex-row flex-wrap gap-3">
                <Each of={setupCards()}>
                  {(status) => {
                    const id = () => status().provider;
                    return (
                      <View class="flex-1 min-w-[280px] max-w-[480px]">
                        <ProviderCard
                          status={status()}
                          displayName={nameOf(id())}
                          models={store.modelsOf(id())}
                          {...storeCardActions(store, id(), () => apiKeyProvider.set(id()))}
                          testID={isPage() ? `settings-provider-${id()}` : `provider-card-${id()}`}
                          onManage={isPage() ? undefined : props.onManage}
                          writeClipboard={props.writeClipboard}
                          settings={
                            isPage()
                              ? {
                                  onUpdate: () => void store.update(id()),
                                  onSwitchAccount: () => void store.switchAccount(id()),
                                  onSignOut: () => void store.signOut(id()),
                                  onReinstall: () => void store.reinstall(id()),
                                  onRemove: () => void store.remove(id()),
                                }
                              : undefined
                          }
                        />
                        <If when={isPage() && store.updateNotice()[id()] != null}>
                          <Text
                            testID={`settings-provider-${id()}-notice`}
                            class="pt-1.5 text-[13px] text-muted-foreground"
                          >
                            {updateNoticeText(nameOf(id()), store.updateNotice()[id()])}
                          </Text>
                        </If>
                        <If when={isPage() && store.actionError()[id()] != null}>
                          <Text
                            testID={`settings-provider-${id()}-error`}
                            class="pt-1.5 text-[13px] text-destructive"
                          >
                            {store.actionError()[id()] ?? ""}
                          </Text>
                        </If>
                      </View>
                    );
                  }}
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
                <Each of={comingSoonProviderIds(props.catalog)}>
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
                  <GitCard store={props.gitSetup} optional={!isPage()} writeClipboard={props.writeClipboard} />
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
                    onPress={openDiagnostics}
                    class="self-start py-0.5"
                  >
                    <Text class="text-[13px] leading-[18px] text-primary underline">
                      Developer details
                    </Text>
                  </NshButton>
                </Panel>
              </View>
            </View>

            <If when={!isPage()}>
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
            </If>
          </View>
        </Scroll>
      </If>

      <StoreApiKeySheet
        store={store}
        provider={apiKeyProvider()}
        onClose={() => apiKeyProvider.set(null)}
      />
    </View>
  );
}
