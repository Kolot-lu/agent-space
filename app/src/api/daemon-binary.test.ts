import { expect, test } from "nsh/test";
import process from "process";
import { daemonBinary, installCommand, isMissingProgram, withFallbackBinary } from "./daemon-binary";

test("an explicit binary wins over KAS_BINARY and PATH", () => {
  expect(daemonBinary({ binary: "/opt/kas" })).toBe("/opt/kas");
});

test("without an option the binary is KAS_BINARY, else kas from PATH", () => {
  const expected = process.env.KAS_BINARY ?? "kas";
  expect(daemonBinary({})).toBe(expected);
});

test("the install command matches the system and names the release script", () => {
  expect(installCommand("darwin")).toContain("install.sh");
  expect(installCommand("linux")).toContain("| sh");
  expect(installCommand("windows")).toContain("install.ps1");
  expect(installCommand("windows")).toContain("iex");
});

test("only ENOENT counts as a missing program", () => {
  expect(isMissingProgram(Object.assign(new Error("x"), { code: "ENOENT" }))).toBe(true);
  expect(isMissingProgram(Object.assign(new Error("x"), { code: "EACCES" }))).toBe(false);
  expect(isMissingProgram(new Error("x"))).toBe(false);
  expect(isMissingProgram(null)).toBe(false);
});

type Call = { command: string; args: string[] };

function enoent(): Error {
  return Object.assign(new Error("no such file"), { code: "ENOENT" });
}

test("kas on PATH is used as it is", async () => {
  const calls: Call[] = [];
  const base = {
    dataDir: "/d",
    token: "t",
    run: async (command: string, args: string[]) => {
      calls.push({ command, args });
      return { code: 0, stdout: "kas 1 (x)", stderr: "" };
    },
  };
  const options = await withFallbackBinary(base, "macos");
  expect(options).toBe(base);
  expect(calls.length).toBe(1);
});

test("kas missing from PATH falls back to the install folder through the shell", async () => {
  const calls: Call[] = [];
  const spawned: Call[] = [];
  const options = await withFallbackBinary(
    {
      dataDir: "/d",
      token: "t",
      run: async (command, args) => {
        calls.push({ command, args });
        if (command === "kas") {
          throw enoent();
        }
        return { code: 0, stdout: "", stderr: "" };
      },
      spawn: (command, args) => {
        spawned.push({ command, args });
        return { pid: 1, on: () => undefined };
      },
    },
    "macos",
  );
  expect(calls.map((c) => c.command)).toEqual(["kas", "/bin/sh"]);
  options.spawn?.("kas", ["serve", "--token", "t"]);
  expect(spawned[0]?.command).toBe("/bin/sh");
  expect(spawned[0]?.args.slice(-3)).toEqual(["serve", "--token", "t"]);
  expect(spawned[0]?.args[1]).toContain(".local/bin/kas");
  await options.run?.("kas", ["--version"]);
  expect(calls[calls.length - 1]?.command).toBe("/bin/sh");
});

test("nothing on PATH or in the install folder leaves the options unchanged", async () => {
  const base = {
    dataDir: "/d",
    token: "t",
    run: async (command: string) => {
      if (command === "kas") {
        throw enoent();
      }
      return { code: 1, stdout: "", stderr: "" };
    },
  };
  expect(await withFallbackBinary(base, "linux")).toBe(base);
});

test("an explicit binary and Windows skip the fallback", async () => {
  const run = async () => {
    throw new Error("must not run");
  };
  const explicit = { binary: "/opt/kas", dataDir: "/d", token: "t", run };
  expect(await withFallbackBinary(explicit, "macos")).toBe(explicit);
  const plain = { dataDir: "/d", token: "t", run };
  expect(await withFallbackBinary(plain, "windows")).toBe(plain);
});
