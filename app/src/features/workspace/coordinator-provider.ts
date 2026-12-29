import { cleanup, effect, signal } from "nsh";
import { getModelSettings, type DaemonClient } from "../../api";
import type { ModelSettings, ProjectId } from "../../generated";

/** The provider the project's coordinator starts with, by the daemon's cascade. */
function providerOf(settings: ModelSettings): string {
  const role = settings.roles.find((entry) => entry.role === "coordinator");
  return (role?.model ?? (settings.project ?? settings.global).coordinator).provider;
}

/**
 * Provider of the coordinator that does not exist yet; `undefined` until it is read, and while
 * there is nothing to ask about (no client passed).
 */
export function createCoordinatorProvider(
  client: () => DaemonClient | undefined,
  project: () => ProjectId | undefined,
): () => string | undefined {
  const read = signal<{ project: ProjectId; provider: string } | null>(null);
  let generation = 0;

  effect(() => {
    const at = client();
    const id = project();
    generation += 1;
    if (at == null || id == null) {
      return;
    }
    const load = (): void => {
      generation += 1;
      const current = generation;
      getModelSettings(at, id).then(
        (settings) => {
          if (current === generation) {
            read.set({ project: id, provider: providerOf(settings) });
          }
        },
        () => undefined,
      );
    };
    load();
    cleanup(
      at.subscribe((event) => {
        if (event.type === "model_settings_changed") {
          load();
        }
      }),
    );
  });

  return () => (read()?.project === project() ? read()?.provider : undefined);
}
