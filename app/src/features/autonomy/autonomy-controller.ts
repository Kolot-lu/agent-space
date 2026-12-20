import { signal } from "nsh";
import {
  errorMessage,
  getAutonomy,
  pauseAutonomy,
  resumeAutonomy,
  setAutonomyPolicy,
  type DaemonClient,
} from "../../api";
import type {
  AutonomyMode,
  AutonomyPolicy,
  AutonomyState,
  ProjectId,
} from "../../generated";

export type AutonomySnapshot = {
  readonly policy: AutonomyPolicy;
  readonly state: AutonomyState;
  readonly tokensUsed: number;
  readonly minutesUsed: number;
};

export type ProjectAutonomyStore = {
  readonly snapshot: () => AutonomySnapshot | null;
  readonly acting: () => boolean;
  readonly error: () => string | null;
  load: (client: DaemonClient) => Promise<void>;
  setMode: (client: DaemonClient, mode: AutonomyMode) => Promise<void>;
  setPolicy: (client: DaemonClient, policy: AutonomyPolicy) => Promise<void>;
  pause: (client: DaemonClient) => Promise<void>;
  resume: (client: DaemonClient) => Promise<void>;
};

const stores = new Map<ProjectId, ProjectAutonomyStore>();

/**
 * Shared autonomy store for one project. Feed, top bar and settings use this.
 */
export function projectAutonomyStore(projectId: ProjectId): ProjectAutonomyStore {
  const existing = stores.get(projectId);
  if (existing != null) {
    return existing;
  }
  const created = createStore(projectId);
  stores.set(projectId, created);
  return created;
}

function createStore(projectId: ProjectId): ProjectAutonomyStore {
  const snapshot = signal<AutonomySnapshot | null>(null);
  const acting = signal(false);
  const error = signal<string | null>(null);
  let generation = 0;

  async function load(client: DaemonClient): Promise<void> {
    const gen = ++generation;
    try {
      const next = await getAutonomy(client, projectId);
      if (gen !== generation) {
        return;
      }
      snapshot.set(next);
      error.set(null);
    } catch (err) {
      if (gen !== generation) {
        return;
      }
      error.set(errorMessage(err));
    }
  }

  async function run(
    client: DaemonClient,
    action: () => Promise<void>,
  ): Promise<void> {
    acting.set(true);
    error.set(null);
    try {
      await action();
      await load(client);
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      acting.set(false);
    }
  }

  return {
    snapshot: () => snapshot(),
    acting: () => acting(),
    error: () => error(),
    load,
    setMode: async (client, mode) => {
      const current = snapshot();
      if (current == null) {
        return;
      }
      await run(client, () =>
        setAutonomyPolicy(client, projectId, { ...current.policy, mode }),
      );
    },
    setPolicy: async (client, policy) => {
      await run(client, () => setAutonomyPolicy(client, projectId, policy));
    },
    pause: async (client) => {
      await run(client, () => pauseAutonomy(client, projectId));
    },
    resume: async (client) => {
      await run(client, () => resumeAutonomy(client, projectId));
    },
  };
}
