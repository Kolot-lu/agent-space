import { Canvas, Path2D, token, type CanvasRenderingContext2D, type Tokens } from "nsh";
import { ICON_PATHS, type IconName, type IconOp } from "./icon-paths";

export type IconSize = 12 | 14 | 16;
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
const pathCache = new Map<string, Path2D>();

function cachedPath(d: string): Path2D {
  const existing = pathCache.get(d);
  if (existing != null) {
    return existing;
  }
  const next = new Path2D(d);
  pathCache.set(d, next);
  return next;
}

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
 */
export function Icon(props: IconProps) {
  const size = props.size ?? 16;
  const colorName = props.color ?? "foreground";
  const ops = ICON_PATHS[props.name];
  const decorative = props.decorative === true;
  return (
    <Canvas
      testID={props.testID}
      accessibilityLabel={decorative ? undefined : props.accessibilityLabel}
      accessibilityElementsHidden={decorative}
      importantForAccessibility={decorative ? "no" : "auto"}
      class={props.class ?? ""}
      style={{ width: size, height: size, flexShrink: 0 }}
      draw={(cx) => {
        const color = token(colorName);
        if (typeof color !== "string") {
          return;
        }
        cx.scale(size / GRID, size / GRID);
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
