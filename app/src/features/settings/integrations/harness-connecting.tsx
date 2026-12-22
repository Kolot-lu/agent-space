import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { IntegrationsController } from "./integrations-controller";
import { forgeSecrets, shopView } from "./integrations-fixtures";
import { ProviderCard } from "./provider-card";

/** A GitLab card whose connect request never settles. */
function Harness() {
  const view = signal(shopView(false));
  const controller: IntegrationsController = {
    view,
    tasks: () => [],
    secrets: () => forgeSecrets(),
    scopes: () => null,
    loading: () => false,
    error: () => null,
    connecting: () => true,
    actionError: () => null,
    connect: () => new Promise(() => undefined),
    disconnect: async () => undefined,
    toggle: async () => undefined,
    saveImportLabel: async () => undefined,
    saveOverride: async () => undefined,
    reload: async () => undefined,
  };
  return (
    <View class="flex-1 bg-background p-4">
      <ProviderCard kind="gitlab" controller={controller} />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
