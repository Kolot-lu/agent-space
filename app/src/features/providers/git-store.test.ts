import { expect, test } from "nsh/test";
import { exchange, openedClient, wait } from "../../api/fake-client";
import type { GitSetupDto } from "../../generated";
import { createGitSetupStore } from "./git-store";

const MISSING: GitSetupDto = { installed: false, install: { kind: "installer" } };
const NO_IDENTITY: GitSetupDto = { installed: true, version: "2.47.1", install: { kind: "installer" } };
const READY: GitSetupDto = { ...NO_IDENTITY, name: "Dev", email: "dev@example.com" };

const reply = (setup: GitSetupDto) =>
  ({ status: "success", output: { type: "git_setup", setup } }) as const;

/** A store that already loaded `setup` from a fake daemon. */
async function loadedStore(setup: GitSetupDto, pollMs?: number) {
  const { client, socket } = await openedClient();
  const store = createGitSetupStore({ pollMs });
  await exchange(socket, store.load(client), reply(setup));
  return { client, socket, store };
}

test("load reads the setup and clears loading", async () => {
  const { client, socket } = await openedClient();
  const store = createGitSetupStore();
  expect(store.loading()).toBe(true);
  const command = await exchange(socket, store.load(client), reply(MISSING));
  expect(command).toEqual({ type: "get_git_setup" });
  expect(store.setup()).toEqual(MISSING);
  expect(store.loading()).toBe(false);
  client.dispose();
});

test("save with a bad identity sends nothing and keeps the field errors", async () => {
  const { client, socket, store } = await loadedStore(NO_IDENTITY);
  const sent = socket.sent.length;
  expect(await store.save("", "nope")).toBe(false);
  expect(socket.sent.length).toBe(sent);
  expect(store.fieldErrors().name).toBe("Enter your name");
  expect(store.fieldErrors().email).toBeDefined();
  client.dispose();
});

test("save sends the trimmed identity and the card turns ready", async () => {
  const { client, socket, store } = await loadedStore(NO_IDENTITY);
  const command = await exchange(
    socket,
    store.save(" Dev ", " dev@example.com "),
    reply(READY),
  );
  expect(command).toEqual({ type: "set_git_identity", name: "Dev", email: "dev@example.com" });
  expect(store.setup()).toEqual(READY);
  expect(store.editing()).toBe(false);
  expect(store.fieldErrors()).toEqual({});
  client.dispose();
});

test("a failed save shows the daemon message and stays editable", async () => {
  const { client, socket, store } = await loadedStore(NO_IDENTITY);
  await exchange(socket, store.save("Dev", "dev@example.com").catch(() => false), {
    status: "failure",
    error: { code: "internal", message: "could not save user.name" },
  });
  expect(store.error()).toContain("could not save");
  expect(store.saving()).toBe(false);
  expect(store.setup()).toEqual(NO_IDENTITY);
  client.dispose();
});

test("install on macOS waits for the installer and polls until git is there", async () => {
  const { client, socket, store } = await loadedStore(MISSING, 20);
  const command = await exchange(socket, store.install(), reply(MISSING));
  expect(command).toEqual({ type: "install_git" });
  expect(store.installing()).toBe(true);

  await wait(40);
  expect(await exchange(socket, Promise.resolve(), reply(MISSING))).toEqual({ type: "get_git_setup" });
  await wait(10);
  expect(store.installing()).toBe(true);

  await wait(40);
  await exchange(socket, Promise.resolve(), reply(NO_IDENTITY));
  await wait(10);
  expect(store.installing()).toBe(false);
  expect(store.setup()).toEqual(NO_IDENTITY);
  store.detach();
  client.dispose();
});

test("cancel stops waiting for the installer", async () => {
  const { client, socket, store } = await loadedStore(MISSING, 20);
  await exchange(socket, store.install(), reply(MISSING));
  store.cancelInstall();
  const sent = socket.sent.length;
  await wait(60);
  expect(socket.sent.length).toBe(sent);
  expect(store.installing()).toBe(false);
  client.dispose();
});

test("install on Windows ends when winget returns", async () => {
  const { client, socket, store } = await loadedStore({ ...MISSING, install: { kind: "winget" } });
  await exchange(socket, store.install(), reply({ ...NO_IDENTITY, install: { kind: "winget" } }));
  expect(store.installing()).toBe(false);
  expect(store.setup()?.installed).toBe(true);
  client.dispose();
});

test("skip and unskip toggle the skipped flag; refresh leaves installing when git appears", async () => {
  const { client, socket, store } = await loadedStore(MISSING);
  store.skip();
  expect(store.skipped()).toBe(true);
  store.unskip();
  expect(store.skipped()).toBe(false);
  await exchange(socket, store.refresh(), reply(NO_IDENTITY));
  expect(store.setup()?.installed).toBe(true);
  client.dispose();
});
