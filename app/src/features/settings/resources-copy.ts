import type {
  BackgroundGate,
  CommandLimits,
  DeviceProfile,
  HostFacts,
  PauseReason,
  ResourceBudget,
  ResourceView,
} from "../../generated";
import type { StatusKind } from "../../ui";
import type { ResourcesDraft } from "./resources-validation";

const BYTES_PER_GB = 1024 * 1024 * 1024;

export const DEVICE_PROFILE_OPTIONS: readonly {
  readonly value: DeviceProfile;
  readonly label: string;
  readonly description: string;
}[] = [
  {
    value: "dedicated",
    label: "Dedicated server",
    description:
      "The machine is for agents. More heavy commands at once; full disk is cleaned automatically.",
  },
  {
    value: "personal",
    label: "Personal computer",
    description:
      "You work here too. CPU and RAM kept for you; background work pauses on battery or when busy; cleanup only asks.",
  },
];

export type BudgetTile = {
  readonly id: string;
  readonly label: string;
  readonly value: string;
};

export type BackgroundStatusCopy = {
  readonly kind: StatusKind;
  readonly label: string;
};

/**
 * Hardware line: CPUs, RAM, and battery only when the machine has one.
 */
export function hardwareLine(facts: HostFacts): string {
  const ramGb = Math.max(1, Math.round(facts.ram_total_bytes / BYTES_PER_GB));
  const parts = [`${facts.logical_cpus} CPUs`, `${ramGb} GB RAM`];
  if (facts.has_battery) {
    parts.push(facts.on_battery === true ? "on battery" : "plugged in");
  }
  return parts.join(" · ");
}

/** Visible name for a device profile. */
export function profileLabel(profile: DeviceProfile): string {
  return profile === "dedicated" ? "Dedicated server" : "Personal computer";
}

/** Read-only budget tiles for “What this profile gives”. */
export function budgetTiles(budget: ResourceBudget): readonly BudgetTile[] {
  return [
    {
      id: "heavy",
      label: "Heavy commands at once",
      value: String(budget.heavy_cap),
    },
    {
      id: "threads",
      label: "Background threads",
      value: String(budget.background_threads),
    },
    {
      id: "cpu",
      label: "CPU kept free for you",
      value: `${budget.reserve_cpu_percent} %`,
    },
    {
      id: "ram",
      label: "RAM kept free",
      value: `${budget.reserve_ram_percent} %`,
    },
  ];
}

/** Status pill copy for the background gate. */
export function backgroundStatusCopy(gate: BackgroundGate): BackgroundStatusCopy {
  if (gate.state === "run") {
    const threads = gate.threads === 1 ? "1 thread" : `${gate.threads} threads`;
    return { kind: "running", label: `Background work: Running · ${threads}` };
  }
  return {
    kind: "paused",
    label: `Background work: ${pauseReasonCopy(gate.reason)}`,
  };
}

/** Pause-reason copy matching the Resources design. */
export function pauseReasonCopy(reason: PauseReason): string {
  if (reason.reason === "on_battery") {
    return "Paused · on battery";
  }
  if (reason.reason === "cpu_busy") {
    return `Paused · CPU busy (${reason.percent} %)`;
  }
  if (reason.reason === "memory_low") {
    return `Paused · memory low (${reason.available_percent} % free)`;
  }
  const noun = reason.count === 1 ? "command" : "commands";
  return `Paused · ${reason.count} heavy ${noun} running`;
}

/** Toast after a profile change. */
export function profileToastText(profile: DeviceProfile): string {
  return `Profile set to ${profileLabel(profile)}. Limits updated.`;
}

/** Automatic limits the current profile would apply. */
export function autoLimitsOf(view: ResourceView): CommandLimits {
  return view.auto_limits;
}

export type CustomLimitFields = {
  readonly heavy: boolean;
  readonly policy: boolean;
  readonly warn: boolean;
  readonly act: boolean;
  readonly count: number;
};

/** Per-field custom markers: manual mode and the draft differs from auto limits. */
export function customLimitFields(
  mode: ResourceView["limits_mode"],
  draft: ResourcesDraft,
  auto: CommandLimits,
): CustomLimitFields {
  if (mode !== "manual") {
    return { heavy: false, policy: false, warn: false, act: false, count: 0 };
  }
  const heavy = draft.heavyCap !== auto.heavy_cap;
  const policy = draft.policy !== auto.memory_policy;
  const warn = draft.warnAt !== 100 - auto.min_ram_available_percent;
  const act = draft.actAt !== auto.act_ram_percent;
  return {
    heavy,
    policy,
    warn,
    act,
    count: [heavy, policy, warn, act].filter(Boolean).length,
  };
}

/** “N fields differ from the profile”, or empty when none differ. */
export function customFieldsHint(count: number): string {
  if (count <= 0) {
    return "";
  }
  if (count === 1) {
    return "1 field differs from the profile";
  }
  return `${count} fields differ from the profile`;
}
