import process from "process";
import { Text, View, mount, signal, untracked } from "nsh";
import { Window } from "nsh/desktop";
import type { Command, Outcome } from "../../../generated";
import { createFakeDevice } from "../../../shell/devices/fake-device";
import { PreviewSettings } from "./preview-settings";

function Harness() {
  const log = signal("");
  const ready = signal(false);
  let stored: string | null = "/usr/bin/chromium";
  const device = createFakeDevice({
    answer: (command) => {
      log.set(`${untracked(log)}${JSON.stringify(command)}\n`);
      if (command.type === "set_preview_settings") {
        stored = command.browser_path ?? null;
      }
      return { type: "preview_settings", ...(stored != null ? { browser_path: stored } : {}) };
    },
  });
  const real = device.client.request.bind(device.client);
  device.client.request = (command: Command): Promise<Outcome> =>
    command.type === "set_preview_settings" && command.browser_path === "/nope"
      ? Promise.resolve({
          status: "failure",
          error: { code: "bad_request", message: "browser path is not an executable file" },
        })
      : real(command);
  device.client.start();
  setTimeout(() => {
    device.welcome();
    setTimeout(() => ready.set(true), 10);
  }, 0);
  return (
    <View class="flex-1 bg-background">
      <If when={ready()}>
        <PreviewSettings client={device.client} />
      </If>
      <If when={(process.env.KAS_SCREENSHOT_DIR ?? "") === ""}>
        <Text class="text-[11px] text-muted-foreground">{log()}</Text>
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main" title="Preview settings">
    <Harness />
  </Window>
));
