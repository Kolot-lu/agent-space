/**
 * Dialog / result view models for Panic (props only; daemon wiring is separate).
 */

export type PanicPreviewView = {
  readonly runningCommands: number;
  readonly queuedCommands: number;
  readonly agentCount: number;
  readonly projectNames: readonly string[];
};

export type PanicResultView = {
  readonly killedCommands: number;
  readonly cancelledCommands: number;
  readonly pausedAgents: number;
  readonly failures: readonly string[];
};

/** Running + queued agent commands that Panic would stop. */
export function panicCommandCount(preview: PanicPreviewView): number {
  return preview.runningCommands + preview.queuedCommands;
}

/** True when confirm would not stop or pause anything. */
export function isNothingToStop(preview: PanicPreviewView): boolean {
  return panicCommandCount(preview) === 0 && preview.agentCount === 0;
}

/** "5 commands killed · shop-api, landing" preview row. */
export function formatCommandsPreviewLine(preview: PanicPreviewView): string {
  const count = panicCommandCount(preview);
  const noun = count === 1 ? "command" : "commands";
  const names = preview.projectNames.join(", ");
  if (names === "") {
    return `${count} ${noun} killed`;
  }
  return `${count} ${noun} killed · ${names}`;
}

/** "5 agents paused · resume each one when ready" preview row. */
export function formatAgentsPreviewLine(preview: PanicPreviewView): string {
  const noun = preview.agentCount === 1 ? "agent" : "agents";
  return `${preview.agentCount} ${noun} paused · resume each one when ready`;
}

/** Toast line after Panic: "Stopped: 5 commands, 3 agents paused". */
export function formatPanicResultLine(result: PanicResultView): string {
  const commands = result.killedCommands + result.cancelledCommands;
  const cmdNoun = commands === 1 ? "command" : "commands";
  const agentNoun = result.pausedAgents === 1 ? "agent" : "agents";
  return `Stopped: ${commands} ${cmdNoun}, ${result.pausedAgents} ${agentNoun} paused`;
}
