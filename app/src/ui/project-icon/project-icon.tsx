import { Image, Text, View, colorScheme } from "nsh";
import type { ProjectIcon as ProjectIconWire } from "../../generated";
import { iconColorTint } from "../icon-colors";
import { projectMonogramLetter } from "./monogram";

/** Supported tile sizes from the design sheet. */
export type ProjectIconSize = 16 | 18 | 20 | 28 | 40 | 64;

export type ProjectIconProps = {
  readonly icon: ProjectIconWire;
  /** Display name; first grapheme becomes the monogram letter. */
  readonly name: string;
  readonly size: ProjectIconSize;
  /**
   * Resolved image bytes as a data URL. When absent for `kind: "image"`,
   * the monogram is shown until the parent loads it.
   */
  readonly imageData?: string | null;
  readonly testID?: string;
};

const RADIUS_RATIO = 0.24;

const MONO_PX: Record<ProjectIconSize, number> = {
  16: 8,
  18: 9,
  20: 10,
  28: 14,
  40: 20,
  64: 32,
};

const EMOJI_PX: Record<ProjectIconSize, number> = {
  16: 9,
  18: 10,
  20: 12,
  28: 16,
  40: 23,
  64: 36,
};

/**
 * Square project identity tile: monogram, emoji on a color tint, or cropped image.
 *
 * Kind / image / name are read in bindings so a live `project_saved` (or draft
 * preview) swaps the glyph without remounting the tile.
 */
export function ProjectIcon(props: ProjectIconProps) {
  function showImage(): boolean {
    return (
      props.icon.kind === "image" &&
      props.imageData != null &&
      props.imageData !== ""
    );
  }

  function showEmoji(): boolean {
    return props.icon.kind === "emoji" && !showImage();
  }

  function showMonogram(): boolean {
    return !showImage() && !showEmoji();
  }

  function emojiBackground(): string | undefined {
    if (props.icon.kind !== "emoji") {
      return undefined;
    }
    return iconColorTint(
      props.icon.color,
      colorScheme() === "dark" ? "dark" : "light",
    );
  }

  function glyphTestId(kind: "emoji" | "monogram" | "image"): string | undefined {
    return props.testID != null ? `${props.testID}-${kind}` : undefined;
  }

  return (
    <View
      testID={props.testID}
      accessibilityLabel={`${props.name} icon`}
      role="image"
      class={[
        "items-center justify-center flex-none overflow-hidden",
        showMonogram() ? "bg-surface-3 border-[0.5px] border-line-2" : "",
        showImage() ? "border-[0.5px] border-border" : "",
      ].join(" ")}
      style={{
        width: props.size,
        height: props.size,
        borderRadius: Math.round(props.size * RADIUS_RATIO),
        backgroundColor: showEmoji() ? emojiBackground() : undefined,
      }}
    >
      <If when={showImage()}>
        <Image
          testID={glyphTestId("image")}
          src={props.imageData ?? ""}
          style={{
            width: props.size,
            height: props.size,
            objectFit: "cover",
          }}
        />
      </If>
      <If when={showEmoji()}>
        <Text
          testID={glyphTestId("emoji")}
          class="leading-none text-center"
          style={{ fontSize: EMOJI_PX[props.size] }}
        >
          {props.icon.kind === "emoji" ? props.icon.emoji : ""}
        </Text>
      </If>
      <If when={showMonogram()}>
        <Text
          testID={glyphTestId("monogram")}
          class="font-semibold text-muted-foreground leading-none text-center"
          style={{ fontSize: MONO_PX[props.size] }}
        >
          {projectMonogramLetter(props.name)}
        </Text>
      </If>
    </View>
  );
}
