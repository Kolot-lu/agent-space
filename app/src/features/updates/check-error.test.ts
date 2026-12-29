import { expect, test } from "nsh/test";
import { appUpdateCheckBannerError } from "./check-error";

test("404 on the manifest is not an error line", () => {
  const err = new Error(
    "https://github.com/Kolot-lu/agent-space/releases/latest/download/latest.json: HTTP 404",
  );
  expect(appUpdateCheckBannerError(err)).toBe(null);
});

test("503 becomes a short line without the URL", () => {
  const err = new Error("https://example.test/latest.json: HTTP 503 Service Unavailable");
  expect(appUpdateCheckBannerError(err)).toBe("Could not check for updates: the server answered 503");
});

test("a network error becomes a short plain line", () => {
  const err = new Error("NetworkError when attempting to fetch resource.");
  expect(appUpdateCheckBannerError(err)).toBe("Could not check for updates: no internet connection");
});

test("an unrelated not-found message is not treated as a missing manifest", () => {
  const err = new Error("binary not found");
  expect(appUpdateCheckBannerError(err)).toBe("Could not check for updates: binary not found");
});
