import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import type { GitSetupDto } from "../../generated";
import { GitCard } from "./git-card";
import { createGitSetupStore } from "./git-store";

export type GitCardHarnessMode = "states" | "form";

const MAC: GitSetupDto = { installed: false, install: { kind: "installer" } };
const LINUX: GitSetupDto = {
  installed: false,
  install: { kind: "command", text: "sudo apt install git" },
};
const NO_IDENTITY: GitSetupDto = { installed: true, version: "2.47.1", install: { kind: "installer" } };
const READY: GitSetupDto = {
  ...NO_IDENTITY,
  name: "Ana Lopez",
  email: "ana@example.com",
};

function card(id: string, setup: GitSetupDto, optional = false) {
  const store = createGitSetupStore({ initial: setup });
  return (
    <View class="w-[340px]">
      <GitCard
        store={store}
        optional={optional}
        testID={id}
        writeClipboard={() => Promise.resolve("written")}
      />
    </View>
  );
}

/**
 * Git card on fixed fake state, no daemon: the design's states side by side, or one card that
 * needs a name so a test can type and press Save.
 */
export function mountGitCardHarness(mode: GitCardHarnessMode): void {
  mount(() => (
    <Window id="main">
      <View class="flex-1 p-4 flex-row flex-wrap gap-3 items-start bg-background">
        {mode === "form"
          ? card("git-card", NO_IDENTITY)
          : [
              card("git-mac", MAC),
              card("git-linux", LINUX),
              card("git-identity", NO_IDENTITY),
              card("git-ready", READY),
              card("git-optional", MAC, true),
            ]}
      </View>
    </Window>
  ));
}
