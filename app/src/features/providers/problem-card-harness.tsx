import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { ProviderSetupStatus, SetupFix } from "../../generated";
import { ProviderCard } from "./provider-card";

const pressed = signal<string[]>([]);

function problem(
  provider: string,
  fix: SetupFix,
  source: "app_managed" | "user_install",
  found: readonly string[] = [],
): ProviderSetupStatus {
  return {
    provider,
    state: "problem",
    found: found.map((path) => ({ path, source: "user_install" as const })),
    binary: { path: `/programs/${provider}/bin`, source },
    problem: { message: `The ${provider} program has a problem`, fix },
  };
}

function card(id: string, status: ProviderSetupStatus) {
  const note = (what: string) => () => pressed.set([...pressed(), `${id}:${what}`]);
  return (
    <View class="w-[300px]">
      <ProviderCard
        status={status}
        testID={id}
        onSignIn={note("sign_in")}
        onInstall={note("install")}
        onUseBinary={(path) => note(`use ${path}`)()}
        repair={{
          onUpdate: note("update"),
          onReinstall: note("reinstall"),
          onRemove: note("remove"),
        }}
      />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <View class="flex-1 p-4 gap-3 bg-background">
      <Text testID="pressed" class="text-foreground">
        {pressed().join(",")}
      </Text>
      <View class="flex-row flex-wrap gap-3 items-start">
        {card("claude-reinstall", problem("claude", "reinstall", "app_managed"))}
        {card("cursor-reinstall", problem("cursor", "reinstall", "app_managed"))}
        {card("claude-copy", problem("claude", "install_copy", "user_install"))}
        {card("cursor-copy", problem("cursor", "install_copy", "user_install"))}
        {card("claude-use", problem("claude", "use_found", "user_install", ["/usr/local/bin/claude"]))}
        {card("cursor-sign", problem("cursor", "sign_in", "app_managed"))}
        {card("claude-failed", problem("claude", "install_failed", "app_managed"))}
        {card("cursor-other", problem("cursor", "other", "user_install"))}
      </View>
    </View>
  </Window>
));
