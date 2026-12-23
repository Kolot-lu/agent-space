import { expect, test } from "nsh/test";
import { exchange, openedClient } from "./fake-client";
import { listRepoFiles } from "./repo-files";
import { SAMPLE_PROJECT_ID } from "./sample-project";

test("list_repo_files sends the query and limit and returns the paths", async () => {
  const { client, socket } = await openedClient();
  const pending = listRepoFiles(client, SAMPLE_PROJECT_ID, "comp", 8);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "repo_files", paths: ["src/composer.tsx"] },
  });
  expect(command).toEqual({
    type: "list_repo_files",
    project: SAMPLE_PROJECT_ID,
    query: "comp",
    limit: 8,
  });
  expect(await pending).toEqual(["src/composer.tsx"]);
});

test("list_repo_files omits an empty query and no limit", async () => {
  const { client, socket } = await openedClient();
  const pending = listRepoFiles(client, SAMPLE_PROJECT_ID, "");
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "repo_files", paths: [] },
  });
  expect(command).toEqual({ type: "list_repo_files", project: SAMPLE_PROJECT_ID });
});
