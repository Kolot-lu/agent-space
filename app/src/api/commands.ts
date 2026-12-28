import type {
  AgentId,
  CommandId,
  CommandLimits,
  CommandRun,
  Event,
  ProjectId,
  SystemLoadSnapshot,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

export type ListCommandsFilter = {
  readonly project?: ProjectId;
  readonly agent?: AgentId;
  readonly includeFinished?: boolean;
};

/**
 * Lists command runs (`list_commands`).
 */
export async function listCommands(
  client: DaemonClient,
  filter: ListCommandsFilter = {},
): Promise<CommandRun[]> {
  const outcome = await client.request({
    type: "list_commands",
    project: filter.project,
    agent: filter.agent,
    include_finished: filter.includeFinished ?? true,
  });
  return expectOutput(outcome, "commands", "list_commands").commands;
}

/**
 * Trailing output lines for a run (`get_command_output`).
 */
export async function getCommandOutput(
  client: DaemonClient,
  id: CommandId,
  tail?: number,
): Promise<string[]> {
  const outcome = await client.request({
    type: "get_command_output",
    id,
    tail,
  });
  return expectOutput(outcome, "command_lines", "get_command_output").lines;
}

/**
 * Kills a running command (`kill_command`).
 */
export async function killCommand(
  client: DaemonClient,
  id: CommandId,
  reason?: string,
): Promise<CommandRun> {
  const outcome = await client.request({
    type: "kill_command",
    id,
    reason,
  });
  return expectOutput(outcome, "command_run", "kill_command").run;
}

/**
 * Cancels a queued command (`cancel_command`).
 */
export async function cancelCommand(
  client: DaemonClient,
  id: CommandId,
): Promise<CommandRun> {
  const outcome = await client.request({ type: "cancel_command", id });
  return expectOutput(outcome, "command_run", "cancel_command").run;
}

/**
 * Moves a queued command to the front (`move_command_to_front`).
 */
export async function moveCommandToFront(
  client: DaemonClient,
  id: CommandId,
): Promise<void> {
  const outcome = await client.request({ type: "move_command_to_front", id });
  expectOutput(outcome, "done", "move_command_to_front");
}

/**
 * Updates admission limits (`set_command_limits`).
 */
export async function setCommandLimits(
  client: DaemonClient,
  limits: CommandLimits,
): Promise<void> {
  const outcome = await client.request({ type: "set_command_limits", limits });
  expectOutput(outcome, "done", "set_command_limits");
}

/**
 * Current load, heavy count and limits (`get_system_load`).
 */
export async function getSystemLoad(
  client: DaemonClient,
): Promise<SystemLoadSnapshot> {
  const outcome = await client.request({ type: "get_system_load" });
  return expectOutput(outcome, "system_load", "get_system_load").snapshot;
}

export type CommandSavedHandler = (run: CommandRun) => void;
export type SystemLoadHandler = (snapshot: {
  readonly load: SystemLoadSnapshot["load"];
  readonly runningHeavy: number;
  /** Short commands running beside the heavy ones. */
  readonly runningLight: number;
  readonly limits: CommandLimits;
}) => void;

/**
 * Subscribes to `command_saved` events. Returns an unsubscribe function.
 */
export function onCommandSaved(
  client: DaemonClient,
  handler: CommandSavedHandler,
): () => void {
  return client.subscribe((event: Event) => {
    if (event.type === "command_saved") {
      handler(event.run);
    }
  });
}

/**
 * Subscribes to `system_load` events. Returns an unsubscribe function.
 */
export function onSystemLoad(
  client: DaemonClient,
  handler: SystemLoadHandler,
): () => void {
  return client.subscribe((event: Event) => {
    if (event.type === "system_load") {
      handler({
        load: event.load,
        runningHeavy: event.running_heavy,
        runningLight: event.running_light ?? 0,
        limits: event.limits,
      });
    }
  });
}
