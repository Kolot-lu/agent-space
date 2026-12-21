import { Text, View } from "nsh";
import { createSkillsFakeClient } from "./skills-fake-client";
import { SKILL_FOLDER, SKILLS_PROJECT } from "./skills-fixtures";
import { mountToolingWindow, ToolingHarness } from "./tooling-harness";

export type SkillsHarnessMode = "settings" | "nav" | "empty" | "shot" | "git-error";

/** Fake-daemon skills settings harness. */
export function mountSkillsHarness(mode: SkillsHarnessMode): void {
  function Harness() {
    const fake = createSkillsFakeClient({
      empty: mode === "empty",
      pending: mode === "shot" || mode === "settings",
      failGit: mode === "git-error",
    });
    return (
      <ToolingHarness
        ready={fake.ready}
        client={fake.client}
        project={SKILLS_PROJECT}
        initialSection={mode === "nav" ? "general" : "skills"}
        pickFolder={async () => SKILL_FOLDER}
        toolbar={
          mode === "settings" || mode === "nav" ? (
            <Text
              testID="skills-harness-log"
              class="px-2 py-1 text-[11px] text-muted-foreground"
            >
              {fake.commandLog() === "" ? "no-command" : fake.commandLog()}
            </Text>
          ) : undefined
        }
      />
    );
  }

  mountToolingWindow(() => <Harness />);
}
