import { Text, View, mount } from "nsh";
import { Window } from "nsh/desktop";
import { ProjectSettingsShell } from "../settings/project-settings-shell";
import { createShopFakeClient, type ShopFakeOptions } from "./shop-fake-client";
import { SHOP_PROJECT, NOW_MS } from "./sample-fixtures";

export type ShopHarnessMode =
  | "repositories"
  | "repositories-empty"
  | "repositories-error"
  | "repositories-remove-error"
  | "repositories-access-error"
  | "repositories-pr"
  | "repositories-long-branch"
  | "secrets"
  | "secrets-empty"
  | "secrets-error"
  | "secrets-reveal-error"
  | "secrets-rotate"
  | "nav";

/** Settings harness for Repositories and Secrets. */
export function mountShopHarness(mode: ShopHarnessMode): void {
  function Harness() {
    const fake = createShopFakeClient(optionsOf(mode));
    const section =
      mode === "nav"
        ? "general"
        : mode.startsWith("repositories")
          ? "repositories"
          : "secrets";
    return (
      <View class="flex-1 bg-background">
        <Text
          testID="shop-harness-log"
          class="px-2 py-1 text-[11px] text-muted-foreground"
        >
          {fake.commandLog() === "" ? "no-command" : fake.commandLog()}
        </Text>
        <If when={fake.ready()}>
          <ProjectSettingsShell
            client={fake.client}
            project={SHOP_PROJECT}
            initialSection={section}
            nowMs={() => NOW_MS}
            pickFolder={async () => `${SHOP_PROJECT.root}/infra`}
          />
        </If>
      </View>
    );
  }
  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}

function optionsOf(mode: ShopHarnessMode): ShopFakeOptions {
  if (mode === "repositories-empty") {
    return { emptyRepos: true, grant: false };
  }
  if (mode === "repositories-error") {
    return { loadError: "daemon unavailable", grant: false };
  }
  if (mode === "repositories-remove-error") {
    return {
      removeError: "backend still has a checkout in backend",
      grant: false,
    };
  }
  if (mode === "repositories-access-error") {
    return { accessError: "role is not in this project", grant: false };
  }
  if (mode === "secrets-empty") {
    return { emptySecrets: true, grant: false };
  }
  if (mode === "secrets-error") {
    return { loadError: "daemon unavailable", grant: false };
  }
  if (mode === "secrets-reveal-error") {
    return { revealError: "Reveal needs OS authentication.", grant: false };
  }
  if (mode === "secrets-rotate") {
    return { rotateRuns: ["dddddddd-dddd-4ddd-8ddd-ddddddddddd1"], grant: false };
  }
  if (mode === "repositories-long-branch") {
    return { grant: false, longBranch: true };
  }
  if (mode === "repositories-pr") {
    return { grant: false, prMode: true };
  }
  if (mode === "repositories") {
    return { grant: false };
  }
  return {};
}
