import { cleanup, computed, effect, signal } from "nsh";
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
  // `undefined`: the icon has to be fetched from the cache.
  const direct = computed((): string | null | undefined => {
    const preset = props.imageData;
    if (preset != null && preset !== "") {
      return preset;
    }
    if (props.project.icon.kind !== "image" || props.iconCache == null) {
      return null;
    }
    return undefined;
  });
  const fetched = signal<string | null>(null);
  const loaded = (): string | null => {
    const value = direct();
    return value === undefined ? fetched() : value;
  };

  effect(() => {
    const cache = props.iconCache;
    const id = props.project.id;
    if (direct() !== undefined || cache == null) {
      return;
    }
    let cancelled = false;
    void cache.getDataUrl(id).then((url) => {
      if (!cancelled) {
        fetched.set(url);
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
