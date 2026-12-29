import { visibleProviders } from "../../dev-mode";
import type { ProviderInfo, ProviderSetupStatus } from "../../generated";
import { availableProviders, displayNameOf, plannedProviders } from "../../ui";
import { providerMeta } from "./provider-meta";
import type { ProviderSetupStore } from "./store";

/** Provider ids shown as setup cards: catalog entries the daemon marks available. */
export function setupProviderIds(
  catalog: readonly ProviderInfo[] | undefined,
  statuses: readonly ProviderSetupStatus[],
): string[] {
  if (catalog == null || catalog.length === 0) {
    return visibleProviders(statuses.map((row) => ({ id: row.provider }))).map((row) => row.id);
  }
  return visibleProviders(availableProviders(catalog)).map((row) => row.id);
}

/** Provider ids shown as Coming soon: catalog entries the daemon marks planned. */
export function comingSoonProviderIds(catalog: readonly ProviderInfo[] | undefined): string[] {
  return plannedProviders(catalog ?? []).map((row) => row.id);
}

/** Status row for `id`, or a not-installed placeholder. */
export function statusOrPlaceholder(
  id: string,
  statuses: readonly ProviderSetupStatus[],
): ProviderSetupStatus {
  return statuses.find((row) => row.provider === id) ?? { provider: id, state: "not_installed", found: [] };
}

/** Display name from the catalog, falling back to the static copy. */
export function providerNameOf(id: string, catalog: readonly ProviderInfo[] | undefined): string {
  if (catalog != null && catalog.length > 0) {
    return displayNameOf(id, catalog);
  }
  return providerMeta(id).displayName;
}

/** Setup cards to show, in catalog order. */
export function setupCardStatuses(
  catalog: readonly ProviderInfo[] | undefined,
  statuses: readonly ProviderSetupStatus[],
): ProviderSetupStatus[] {
  return setupProviderIds(catalog, statuses).map((id) => statusOrPlaceholder(id, statuses));
}

/** `ProviderCard` props that run the store's setup actions for provider `id`. */
export function storeCardActions(
  store: ProviderSetupStore,
  id: string,
  onApiKey: () => void,
) {
  return {
    busy: store.busy()[id] != null,
    onInstall: () => void store.install(id),
    onCancelInstall: () => void store.cancelInstall(id),
    // "Use it" says it downloads the adapter when one is missing, so it does.
    onUseBinary: (path: string) =>
      void store.useBinary(id, path).then((status) => {
        if (status?.adapter_download != null) {
          void store.install(id);
        }
      }),
    onSignIn: () => void store.signIn(id),
    onApiKey,
    onReopen: () => void store.signInReopen(id),
    onCancelSignIn: () => void store.signInCancel(id),
    repair: {
      onUpdate: () => void store.update(id),
      onReinstall: () => void store.reinstall(id),
      onRemove: () => void store.remove(id),
    },
  };
}
