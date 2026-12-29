import { Scroll, Text, View, signal } from "nsh";
import type { ProviderInfo } from "../../generated";
import { Chip, Panel, ProviderLogo } from "../../ui";
import {
  StoreApiKeySheet,
  comingSoonProviderIds,
  ProviderCard,
  providerNameOf,
  setupCardStatuses,
  storeCardActions,
  type ProviderSetupStore,
  type UpdateNotice,
} from "../providers";

/** The line under a card after Update. */
export function updateNoticeText(name: string, notice: UpdateNotice | undefined): string {
  if (notice == null) {
    return "";
  }
  const version = notice.version == null ? "" : ` ${notice.version}`;
  return notice.kind === "latest"
    ? `${name}${version} is the latest version`
    : `${name} updated to${version}`;
}

export type ProvidersSettingsProps = {
  readonly store: ProviderSetupStore;
  readonly catalog?: readonly ProviderInfo[];
  readonly writeClipboard?: (text: string) => Promise<"written" | "failed" | "requested">;
};

/**
 * Settings › Providers: one card per available provider (settings variant:
 * Update, Switch account, Sign out, Reinstall, Remove), then the coming-soon list.
 */
export function ProvidersSettings(props: ProvidersSettingsProps) {
  const store = props.store;
  const apiKeyProvider = signal<string | null>(null);

  const nameOf = (id: string): string => providerNameOf(id, props.catalog);

  return (
    <View testID="providers-settings" class="flex-1 min-w-0 bg-background">
      <Scroll class="flex-1" contentClass="px-6 py-6">
        <View class="w-full max-w-[980px] gap-4">
          <View class="gap-1">
            <Text
              testID="providers-settings-title"
              class="text-[20px] leading-[26px] font-semibold text-foreground"
            >
              Providers
            </Text>
            <Text class="text-[13px] leading-[18px] text-muted-foreground">
              AI providers on this computer: sign-in, updates and removal.
            </Text>
          </View>

          <View class="flex-row flex-wrap gap-3">
            <Each of={setupCardStatuses(props.catalog, store.statuses() ?? [])}>
              {(status) => {
                const id = () => status().provider;
                return (
                  <View class="flex-1 min-w-[320px] max-w-[480px]">
                    <ProviderCard
                      status={status()}
                      displayName={nameOf(id())}
                      models={store.modelsOf(id())}
                      {...storeCardActions(store, id(), () => apiKeyProvider.set(id()))}
                      testID={`settings-provider-${id()}`}
                      writeClipboard={props.writeClipboard}
                      settings={{
                        onUpdate: () => void store.update(id()),
                        onSwitchAccount: () => void store.switchAccount(id()),
                        onSignOut: () => void store.signOut(id()),
                        onReinstall: () => void store.reinstall(id()),
                        onRemove: () => void store.remove(id()),
                      }}
                    />
                    <If when={store.updateNotice()[id()] != null}>
                      <Text
                        testID={`settings-provider-${id()}-notice`}
                        class="pt-1.5 text-[13px] text-muted-foreground"
                      >
                        {updateNoticeText(nameOf(id()), store.updateNotice()[id()])}
                      </Text>
                    </If>
                    <If when={store.actionError()[id()] != null}>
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

          <View class="gap-1.5">
            <Text class="text-[11px] font-semibold uppercase tracking-wider text-fg-3">
              Coming soon
            </Text>
            <Panel testID="providers-settings-soon" class="overflow-hidden">
              <Each of={comingSoonProviderIds(props.catalog)}>
                {(id) => (
                  <View class="flex-row items-center gap-2.5 px-3 py-2 border-b border-border opacity-70">
                    <ProviderLogo provider={id()} size={20} displayName={nameOf(id())} />
                    <Text class="w-[170px] text-[13px] text-fg-2">{nameOf(id())}</Text>
                    <Text class="flex-1 text-[12px] text-fg-3">
                      {`Support for ${nameOf(id())} is planned.`}
                    </Text>
                    <Chip label="Coming soon" />
                  </View>
                )}
              </Each>
            </Panel>
          </View>
        </View>
      </Scroll>
      <StoreApiKeySheet
        store={store}
        provider={apiKeyProvider()}
        onClose={() => apiKeyProvider.set(null)}
      />
    </View>
  );
}
