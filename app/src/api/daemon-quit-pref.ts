import fs from "fs/promises";
import { join } from "path";
import process from "process";
import { defaultDaemonDataDir } from "./daemon-paths";
import { currentInstance, type Instance } from "./instance";

/** What quitting the app does with an app-started daemon that still has work. */
export type QuitChoice = "ask" | "keep" | "stop";

const FILE_NAME = "quit-choice.json";
const CHOICES: readonly QuitChoice[] = ["ask", "keep", "stop"];

/**
 * Where the choice is kept: the app's own data folder, else the daemon's. An instance with its
 * own data dir keeps it there, since the app folder is shared by every instance.
 */
export function quitChoicePath(instance: Instance = currentInstance()): string {
  return join(instance.dataDir ?? process.dataDir ?? defaultDaemonDataDir(), FILE_NAME);
}

/** Reads the stored choice; "ask" when none is stored or the file is unreadable. */
export async function loadQuitChoice(path: string = quitChoicePath()): Promise<QuitChoice> {
  try {
    const parsed: unknown = JSON.parse(await fs.readFile(path, "utf8"));
    const value = (parsed as { whenAgentsWork?: unknown } | null)?.whenAgentsWork;
    return CHOICES.find((choice) => choice === value) ?? "ask";
  } catch {
    return "ask";
  }
}

/** Stores the choice. */
export async function saveQuitChoice(
  choice: QuitChoice,
  path: string = quitChoicePath(),
): Promise<void> {
  await fs.writeFile(path, `${JSON.stringify({ whenAgentsWork: choice })}\n`);
}
