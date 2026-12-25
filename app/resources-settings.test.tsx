import { expect, open, test } from "nsh/test";

function joined(app: Awaited<ReturnType<typeof open>>): string {
  return app.texts().join("\n");
}

test("personal detected shows battery pause and detected caption", async () => {
  const app = await open("./tests/test-resources-personal.tsx", {
    platform: "macos",
    width: 1200,
    height: 900,
  });
  await app.waitFor("id:resources-device");
  await app.waitFor("text:Detected automatically");
  expect(joined(app)).toContain("This device");
  expect(joined(app)).toContain("10 CPUs · 32 GB RAM · on battery");
  expect(joined(app)).toContain("Background work: Paused · on battery");
  expect(joined(app)).toContain("Limits: Automatic");
});

test("choosing Dedicated server sends set_device_profile and shows the toast", async () => {
  const app = await open("./tests/test-resources-personal.tsx", {
    platform: "macos",
    width: 1200,
    height: 900,
  });
  await app.waitFor("id:resources-profile-dedicated");
  await app.press("id:resources-profile-dedicated");
  await app.waitFor("id:resources-toast");
  await app.waitFor("id:resources-use-detected");
  expect(joined(app)).toContain("Profile set to Dedicated server. Limits updated.");
  expect(joined(app)).toContain("Background work: Running · 8 threads");
  await app.waitUntil(() =>
    joined(app).includes('"type":"set_device_profile"') &&
    joined(app).includes('"profile":"dedicated"'),
  );
});

test("the fast indexing switch is on by default and sends set_fast_indexing", async () => {
  const app = await open("./tests/test-resources-personal.tsx", {
    platform: "macos",
    width: 1200,
    height: 900,
  });
  await app.waitFor("id:resources-fast-indexing-switch");
  expect(joined(app)).toContain("Index faster when idle and plugged in");
  await app.press("id:resources-fast-indexing-switch");
  await app.waitUntil(() =>
    joined(app).includes('"type":"set_fast_indexing"') &&
    joined(app).includes('"enabled":false'),
  );
});

test("Use detected sends a null profile", async () => {
  const app = await open("./tests/test-resources-dedicated.tsx", {
    platform: "macos",
    width: 1200,
    height: 900,
  });
  await app.waitFor("id:resources-use-detected");
  await app.press("id:resources-use-detected");
  await app.waitFor("text:Detected automatically");
  await app.waitUntil(() =>
    joined(app).includes('"type":"set_device_profile"') &&
    joined(app).includes('"profile":null'),
  );
});

test("Use automatic sends use_automatic_limits", async () => {
  const app = await open("./tests/test-resources-manual.tsx", {
    platform: "macos",
    width: 1200,
    height: 900,
  });
  await app.waitFor("id:resources-use-automatic");
  expect(joined(app)).toContain("Limits: Manual");
  await app.waitFor("id:resources-heavy-custom");
  await app.waitFor("id:resources-warn-custom");
  expect(app.shows("id:resources-act-custom")).toBe(false);
  await app.press("id:resources-use-automatic");
  await app.waitFor("text:Limits: Automatic");
  await app.waitUntil(() => joined(app).includes('"type":"use_automatic_limits"'));
});

test("pause reasons render the design copy", async () => {
  const cpu = await open("./tests/test-resources-cpu.tsx");
  await cpu.waitFor("id:resources-background");
  expect(joined(cpu)).toContain("Background work: Paused · CPU busy (92 %)");

  const mem = await open("./tests/test-resources-memlow.tsx");
  await mem.waitFor("id:resources-background");
  expect(joined(mem)).toContain(
    "Background work: Paused · memory low (8 % free)",
  );

  const heavy = await open("./tests/test-resources-heavy.tsx");
  await heavy.waitFor("id:resources-background");
  expect(joined(heavy)).toContain(
    "Background work: Paused · 2 heavy commands running",
  );
});

test("resources_changed updates the background chip", async () => {
  const app = await open("./tests/test-resources-personal.tsx", {
    platform: "macos",
    width: 1200,
    height: 900,
  });
  await app.waitFor("id:resources-background");
  expect(joined(app)).toContain("Paused · on battery");
  await app.press("id:resources-push-changed");
  await app.waitUntil(() =>
    joined(app).includes("Paused · CPU busy (92 %)"),
  );
  expect(joined(app)).toContain("10 CPUs · 32 GB RAM · plugged in");
});
