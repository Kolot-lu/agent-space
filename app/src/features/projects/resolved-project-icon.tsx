import { cleanup, effect, signal } from "nsh";
import type { ProjectIconCache } from "../../api";
import type { Project } from "../../generated";
import { ProjectIcon, type ProjectIconSize } from "../../ui";

export type ResolvedProjectIconProps = {
  readonly project: Project;
  readonly size: ProjectIconSize;
  /** Pre-resolved data URL (tests / screenshots). */
  readonly imageData?: string | null;
  /** Live cache; loads once when `icon.kind` is `image`. */
  readonly iconCache?: ProjectIconCache;
  readonly testID?: string;
};

/**
 * {@link ProjectIcon} that pulls image bytes from the session cache when needed.
 */
export function ResolvedProjectIcon(props: ResolvedProjectIconProps) {
  const loaded = signal<string | null>(props.imageData ?? null);

  effect(() => {
    const project = props.project;
    const preset = props.imageData;
    if (preset != null && preset !== "") {
      loaded.set(preset);
      return;
    }
    if (project.icon.kind !== "image") {
      loaded.set(null);
      return;
    }
    const cache = props.iconCache;
    if (cache == null) {
      loaded.set(null);
      return;
    }
    let cancelled = false;
    void cache.getDataUrl(project.id).then((url) => {
      if (!cancelled) {
        loaded.set(url);
      }
    });
    cleanup(() => {
      cancelled = true;
    });
  });

  return (
    <ProjectIcon
      icon={props.project.icon}
      name={props.project.name}
      size={props.size}
      imageData={loaded()}
      testID={props.testID}
    />
  );
}
