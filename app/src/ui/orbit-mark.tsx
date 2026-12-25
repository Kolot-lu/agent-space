import { Canvas, cleanup, reduceMotion, signal, token } from "nsh";
import { PRODUCT_NAME } from "./mark";
import { MARK_DOT_RADIUS, MARK_LETTER, MARK_ORBIT, MARK_TILT } from "./mark-geometry";

const { x: CENTER_X, y: CENTER_Y, radiusX: RADIUS_X, radiusY: RADIUS_Y } = MARK_ORBIT;

export type OrbitMarkProps = {
  /** Drawn size in points. */
  readonly size?: number;
  /** Milliseconds for one trip of the dot around the ring. */
  readonly periodMs?: number;
  /** Fixes the dot at this share (0..1) of the orbit and stops the motion. */
  readonly phase?: number;
  readonly testID?: string;
};

/**
 * The A-in-orbit mark with its dot travelling the ring. Stands still when the
 * user asked for reduced motion or a fixed `phase` is given.
 */
export function OrbitMark(props: OrbitMarkProps) {
  const size = props.size ?? 64;
  const period = props.periodMs ?? 1800;
  const progress = signal(props.phase ?? 0);
  if (props.phase == null && !reduceMotion()) {
    const started = Date.now();
    let frame = 0;
    const tick = (): void => {
      progress.set(((Date.now() - started) % period) / period);
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    cleanup(() => cancelAnimationFrame(frame));
  }
  return (
    <Canvas
      testID={props.testID}
      accessibilityLabel={PRODUCT_NAME}
      role="image"
      style={{ width: size, height: size, flexShrink: 0 }}
      draw={(cx) => {
        const color = token("foreground");
        const angle = progress() * Math.PI * 2;
        cx.scale(size / 64, size / 64);
        cx.strokeStyle = color;
        cx.fillStyle = color;
        cx.lineCap = "round";
        cx.lineJoin = "round";
        cx.lineWidth = 5;
        cx.stroke(MARK_LETTER);
        cx.lineWidth = 3;
        cx.beginPath();
        cx.ellipse(CENTER_X, CENTER_Y, RADIUS_X, RADIUS_Y, MARK_TILT, 0, Math.PI * 2);
        cx.stroke();
        const along = RADIUS_X * Math.cos(angle);
        const across = RADIUS_Y * Math.sin(angle);
        const x = CENTER_X + along * Math.cos(MARK_TILT) - across * Math.sin(MARK_TILT);
        const y = CENTER_Y + along * Math.sin(MARK_TILT) + across * Math.cos(MARK_TILT);
        cx.beginPath();
        cx.arc(x, y, MARK_DOT_RADIUS, 0, Math.PI * 2);
        cx.fill();
      }}
    />
  );
}
