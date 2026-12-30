import { expect, test } from "nsh/test";
import { createAppSession } from "../app-session";
import { activeFooterItem } from "./shell-footer";

test("Providers, Devices and Settings highlight their own footer item", () => {
  const session = createAppSession();
  session.openSettings("providers");
  expect(activeFooterItem(session)).toBe("providers");
  session.openSettings("devices");
  expect(activeFooterItem(session)).toBe("devices");
  session.openSettings("models");
  expect(activeFooterItem(session)).toBe("settings");
  session.nav.openProviders();
  expect(session.screen()).toBe("settings");
  expect(session.settingsSection()).toBe("providers");
});
