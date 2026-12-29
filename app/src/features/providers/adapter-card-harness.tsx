import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import type { ProviderSetupStatus } from "../../generated";
import { ProviderCard } from "./provider-card";

const CHOSEN: ProviderSetupStatus = {
  provider: "claude",
  state: "problem",
  found: [],
  problem: {
    message: "KAS still has to download the adapter it starts Claude Code with.",
    fix: "other",
  },
  adapter_download: { bytes: 230_400_000 },
};

const FOUND: ProviderSetupStatus = {
  provider: "claude",
  state: "found",
  found: [{ path: "/usr/local/bin/claude", source: "user_install" }],
  adapter_download: { bytes: 230_400_000 },
};

mount(() => (
  <Window id="main">
    <View class="flex-1 p-4 flex-row gap-3 items-start bg-background">
      <View class="w-[340px]">
        <ProviderCard status={CHOSEN} testID="chosen" />
      </View>
      <View class="w-[340px]">
        <ProviderCard status={FOUND} testID="found" />
      </View>
    </View>
  </Window>
));
