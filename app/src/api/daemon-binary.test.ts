import { expect, test } from "nsh/test";
import process from "process";
import {
  bundledProgram,
  daemonBinary,
  installCommand,
  isMissingProgram,
  mustStopBeforeAppInstall,
  resolveDaemonBinary,
  withFallbackBinary,
} from "./daemon-binary";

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

test("nothing on PATH, in the install folder or bundled leaves the options unchanged", async () => {
  const base = {
    dataDir: "/d",
    token: "t",
    run: async (command: string) => {
      if (command === "kas" || command === bundledProgram("linux")) {
        throw enoent();
      }
      return { code: 1, stdout: "", stderr: "" };
    },
  };
  expect(await withFallbackBinary(base, "linux")).toBe(base);
});

test("the bundled program is named per system", () => {
  expect(bundledProgram("macos")).toBe("asset:/bundled/kas");
  expect(bundledProgram("linux")).toBe("asset:/bundled/kas");
  expect(bundledProgram("windows")).toBe("asset:/bundled/kas.exe");
});

function lookup(present: string[], log: string[]) {
  return async (command: string, args: string[]) => {
    log.push(command === "/bin/sh" ? "install_folder" : command);
    if (command === "/bin/sh") {
      return { code: present.includes("install_folder") ? 0 : 1, stdout: "", stderr: "" };
    }
    if (!present.includes(command)) {
      throw enoent();
    }
    return { code: 0, stdout: `kas 1 ${args.join(" ")}`, stderr: "" };
  };
}

test("candidates are tried in order: PATH, install folder, bundled", async () => {
  const log: string[] = [];
  const result = await resolveDaemonBinary(
    { dataDir: "/d", token: "t", run: lookup(["asset:/bundled/kas"], log) },
    "macos",
  );
  expect(log).toEqual(["kas", "install_folder", "asset:/bundled/kas"]);
  expect(result.source).toBe("bundled");
  expect(daemonBinary(result.options)).toBe("asset:/bundled/kas");
});

test("the bundled daemon is not used while an earlier candidate exists", async () => {
  for (const [present, source] of [
    [["kas", "asset:/bundled/kas"], "path"],
    [["install_folder", "asset:/bundled/kas"], "install_folder"],
  ] as const) {
    const log: string[] = [];
    const result = await resolveDaemonBinary(
      { dataDir: "/d", token: "t", run: lookup([...present], log) },
      "macos",
    );
    expect(result.source).toBe(source);
    expect(log.includes("asset:/bundled/kas")).toBe(false);
  }
});

test("Windows goes from PATH straight to the bundled kas.exe", async () => {
  const log: string[] = [];
  const result = await resolveDaemonBinary(
    { dataDir: "/d", token: "t", run: lookup(["asset:/bundled/kas.exe"], log) },
    "windows",
  );
  expect(log).toEqual(["kas", "asset:/bundled/kas.exe"]);
  expect(result.source).toBe("bundled");
});

test("every candidate missing leaves plain kas, so the spawn reports daemon_missing", async () => {
  const log: string[] = [];
  const result = await resolveDaemonBinary(
    { dataDir: "/d", token: "t", run: lookup([], log) },
    "macos",
  );
  expect(daemonBinary(result.options)).toBe("kas");
  expect(log).toEqual(["kas", "install_folder", "asset:/bundled/kas"]);
});

test("an explicit binary never falls through to the bundled one", async () => {
  const log: string[] = [];
  const result = await resolveDaemonBinary(
    { binary: "/opt/missing-kas", dataDir: "/d", token: "t", run: lookup([], log) },
    "macos",
  );
  expect(result.source).toBe("env");
  expect(log).toEqual([]);
  expect(daemonBinary(result.options)).toBe("/opt/missing-kas");
});

test("only a bundled daemon on Windows is stopped before the app installs", () => {
  expect(mustStopBeforeAppInstall("bundled", "windows")).toBe(true);
  expect(mustStopBeforeAppInstall("bundled", "win32")).toBe(true);
  expect(mustStopBeforeAppInstall("bundled", "macos")).toBe(false);
  expect(mustStopBeforeAppInstall("bundled", "linux")).toBe(false);
  expect(mustStopBeforeAppInstall("path", "windows")).toBe(false);
  expect(mustStopBeforeAppInstall("env", "windows")).toBe(false);
  expect(mustStopBeforeAppInstall(null, "windows")).toBe(false);
});

test("an explicit binary skips the fallback", async () => {
  const run = async () => {
    throw new Error("must not run");
  };
  const explicit = { binary: "/opt/kas", dataDir: "/d", token: "t", run };
  expect(await withFallbackBinary(explicit, "macos")).toBe(explicit);
});

test("Windows has no install-folder fallback", async () => {
  const log: string[] = [];
  const plain = { dataDir: "/d", token: "t", run: lookup([], log) };
  expect(await withFallbackBinary(plain, "windows")).toBe(plain);
  expect(log.includes("install_folder")).toBe(false);
});
