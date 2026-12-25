import { Canvas, Image, View, colorScheme, token } from "nsh";
import appIconDark from "../../assets/logo/app-icon-dark-512.png";
import appIconLight from "../../assets/logo/app-icon-light-512.png";
import {
  MARK_DOT_RADIUS,
  MARK_DOT_REST,
  MARK_LETTER,
  MARK_LETTER_SMALL,
  MARK_ORBIT,
  MARK_ORBIT_SMALL,
  MARK_TILT,
} from "./mark-geometry";

const PRODUCT_NAME = "Kolot Agent Space";

export type MarkProps = {
  /** Drawn size in points. Uses the small mark at 24 px and below. */
  readonly size?: number;
  readonly testID?: string;
  readonly decorative?: boolean;
};

/**
 * A-in-orbit mark in the current theme foreground.
 */
export function Mark(props: MarkProps) {
  const size = props.size ?? 22;
  const small = size <= 24;
  const decorative = props.decorative !== false;
  return (
    <Canvas
      testID={props.testID}
      accessibilityLabel={decorative ? undefined : PRODUCT_NAME}
      accessibilityElementsHidden={decorative}
      importantForAccessibility={decorative ? "no" : "auto"}
      style={{ width: size, height: size, flexShrink: 0 }}
      draw={(cx) => {
        const color = token("foreground");
        const scale = size / 64;
        cx.scale(scale, scale);
        cx.strokeStyle = color;
        cx.fillStyle = color;
        cx.lineCap = "round";
        cx.lineJoin = "round";
        if (small) {
          cx.lineWidth = 8;
          cx.stroke(MARK_LETTER_SMALL);
          cx.lineWidth = 5.5;
          cx.beginPath();
          const { x, y, radiusX, radiusY } = MARK_ORBIT_SMALL;
          cx.ellipse(x, y, radiusX, radiusY, MARK_TILT, 0, Math.PI * 2);
          cx.stroke();
          return;
        }
        cx.lineWidth = 5;
        cx.stroke(MARK_LETTER);
        cx.lineWidth = 3;
        cx.beginPath();
        const { x, y, radiusX, radiusY } = MARK_ORBIT;
        cx.ellipse(x, y, radiusX, radiusY, MARK_TILT, 0, Math.PI * 2);
        cx.stroke();
        cx.beginPath();
        cx.arc(MARK_DOT_REST.x, MARK_DOT_REST.y, MARK_DOT_RADIUS, 0, Math.PI * 2);
        cx.fill();
      }}
    />
  );
}

export type AppIconTileProps = {
  readonly size?: number;
  readonly testID?: string;
};

/**
 * 56 px app-icon tile: dark artwork in light appearance, light in dark.
 */
export function AppIconTile(props: AppIconTileProps) {
  const size = props.size ?? 56;
  const darkAppearance = colorScheme() === "dark";
  return (
    <View
      testID={props.testID}
      accessibilityLabel={PRODUCT_NAME}
      role="image"
      class="rounded-[13px] overflow-hidden flex-none"
      style={{ width: size, height: size }}
    >
      <Image
        src={darkAppearance ? appIconLight : appIconDark}
        style={{ width: size, height: size, objectFit: "cover" }}
      />
    </View>
  );
}

export { PRODUCT_NAME };
