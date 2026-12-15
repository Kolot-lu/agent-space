import type { IconColor } from "../generated";

/**
 * Tint backgrounds for {@link IconColor} emoji tiles (design ProjectIdentity swatches).
 * Same translucent rgba for light and dark — they sit on surface tiles either way.
 */
export type IconColorTint = {
  readonly light: string;
  readonly dark: string;
};

/** One table for all ten protocol colors. */
export const ICON_COLOR_TINTS: Readonly<Record<IconColor, IconColorTint>> = {
  gray: {
    light: "rgba(92,96,104,0.18)",
    dark: "rgba(163,165,173,0.18)",
  },
  red: {
    light: "rgba(196,35,46,0.18)",
    dark: "rgba(255,123,123,0.18)",
  },
  orange: {
    light: "rgba(232,89,12,0.18)",
    dark: "rgba(232,89,12,0.22)",
  },
  amber: {
    light: "rgba(245,159,0,0.22)",
    dark: "rgba(227,170,67,0.22)",
  },
  green: {
    light: "rgba(47,158,68,0.18)",
    dark: "rgba(86,194,113,0.18)",
  },
  teal: {
    light: "rgba(12,166,120,0.18)",
    dark: "rgba(12,166,120,0.22)",
  },
  blue: {
    light: "rgba(28,126,214,0.18)",
    dark: "rgba(90,162,255,0.18)",
  },
  indigo: {
    light: "rgba(76,110,245,0.18)",
    dark: "rgba(116,140,250,0.18)",
  },
  purple: {
    light: "rgba(132,94,247,0.18)",
    dark: "rgba(184,152,248,0.18)",
  },
  pink: {
    light: "rgba(214,51,108,0.16)",
    dark: "rgba(214,51,108,0.22)",
  },
};

/**
 * Background tint for an emoji project icon in the active color scheme.
 */
export function iconColorTint(
  color: IconColor,
  scheme: "light" | "dark" = "light",
): string {
  return ICON_COLOR_TINTS[color][scheme];
}
