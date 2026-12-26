import { expect, test } from "nsh/test";
import { exchange, openedClient } from "./fake-client";
import { getGitSetup, installGit, setGitIdentity } from "./git-setup";

const SETUP = {
  installed: true,
  version: "2.47.1",
  name: "Dev",
  email: "dev@example.com",
  install: { kind: "installer" },
} as const;

const OUTPUT = { status: "success", output: { type: "git_setup", setup: SETUP } } as const;

test("the git commands send their wire shapes and unwrap the setup", async () => {
  const { client, socket } = await openedClient();

  const read = getGitSetup(client);
  expect(await exchange(socket, read, OUTPUT)).toEqual({ type: "get_git_setup" });
  await expect(read).resolves.toEqual(SETUP);

  const install = installGit(client);
  expect(await exchange(socket, install, OUTPUT)).toEqual({ type: "install_git" });
  await expect(install).resolves.toEqual(SETUP);

  const save = setGitIdentity(client, "Dev", "dev@example.com");
  expect(await exchange(socket, save, OUTPUT)).toEqual({
    type: "set_git_identity",
    name: "Dev",
    email: "dev@example.com",
  });
  await expect(save).resolves.toEqual(SETUP);
  client.dispose();
});
