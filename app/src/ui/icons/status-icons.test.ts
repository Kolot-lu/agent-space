import { expect, test } from "nsh/test";
import { STATUS_KINDS, statusToken } from "../tokens";
import { ICON_PATHS, type IconName } from "./icon-paths";

test("every status token resolves to a vendored icon", () => {
  const mapped: Record<(typeof STATUS_KINDS)[number], IconName> = {
    running: statusToken("running").icon,
    idle: statusToken("idle").icon,
    waiting: statusToken("waiting").icon,
    permission: statusToken("permission").icon,
    paused: statusToken("paused").icon,
    failed: statusToken("failed").icon,
    done: statusToken("done").icon,
    queued: statusToken("queued").icon,
    asleep: statusToken("asleep").icon,
    todo: statusToken("todo").icon,
    review: statusToken("review").icon,
    starting: statusToken("starting").icon,
    command: statusToken("command").icon,
    question: statusToken("question").icon,
    limit: statusToken("limit").icon,
    ready: statusToken("ready").icon,
    stopped: statusToken("stopped").icon,
  };
  for (const kind of STATUS_KINDS) {
    const name = mapped[kind];
    expect(ICON_PATHS[name].length).toBeGreaterThan(0);
  }
});
