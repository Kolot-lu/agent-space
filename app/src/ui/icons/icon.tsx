import { Canvas, token, type CanvasRenderingContext2D, type Tokens } from "nsh";
import { cachedPath } from "../cached-path";
import { ICON_PATHS, type IconName, type IconOp } from "./icon-paths";

export type IconSize = 12 | 14 | 16 | 20;
export type IconColorToken = Extract<keyof Tokens, string>;

export type IconProps = {
  readonly name: IconName;
  readonly size?: IconSize;
  /** Theme color token used to stroke the icon. */
  readonly color?: IconColorToken;
  /** Color class (`text-s-run`); Canvas still strokes with `color`. */
  readonly class?: string;
  readonly testID?: string;
} & (
  | { readonly accessibilityLabel: string; readonly decorative?: false }
  | { readonly decorative: true; readonly accessibilityLabel?: never }
);

const GRID = 24;

function strokeOp(cx: CanvasRenderingContext2D, op: IconOp): void {
  if (op.kind === "path") {
    cx.stroke(cachedPath(op.d));
    return;
  }
  cx.beginPath();
  if (op.kind === "circle") {
    cx.arc(op.cx, op.cy, op.r, 0, Math.PI * 2);
  } else {
    cx.roundRect(op.x, op.y, op.width, op.height, op.rx ?? 0);
  }
  cx.stroke();
}

/**
 * Stroke icon from the vendored Lucide-style set.
 * Name, size and color are read where they are used so live prop updates redraw.
 */
export function Icon(props: IconProps) {
  const decorative = () => props.decorative === true;
  const size = () => props.size ?? 16;
  return (
    <Canvas
      testID={props.testID}
      accessibilityLabel={decorative() ? undefined : props.accessibilityLabel}
      accessibilityElementsHidden={decorative()}
      importantForAccessibility={decorative() ? "no" : "auto"}
      class={props.class ?? ""}
      style={{ width: size(), height: size(), flexShrink: 0 }}
      draw={(cx) => {
        const px = size();
        const colorName = props.color ?? "foreground";
        const ops = ICON_PATHS[props.name];
        const color = token(colorName);
        if (typeof color !== "string") {
          return;
        }
        cx.scale(px / GRID, px / GRID);
        cx.strokeStyle = color;
        cx.lineWidth = 2;
        cx.lineCap = "round";
        cx.lineJoin = "round";
        for (const op of ops) {
          strokeOp(cx, op);
        }
      }}
    />
  );
}
