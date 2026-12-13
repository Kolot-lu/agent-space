import { Canvas, Image, Path2D, View, colorScheme, token } from "nsh";
import appIconDark from "../../assets/logo/app-icon-dark-512.png";
import appIconLight from "../../assets/logo/app-icon-light-512.png";

const MARK = new Path2D("M17 53 32 13 47 53");
const MARK_SMALL = new Path2D("M15 56 32 9 49 56");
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
          cx.stroke(MARK_SMALL);
          cx.lineWidth = 5.5;
          cx.beginPath();
          cx.ellipse(32, 39, 28, 9, (-18 * Math.PI) / 180, 0, Math.PI * 2);
          cx.stroke();
          return;
        }
        cx.lineWidth = 5;
        cx.stroke(MARK);
        cx.lineWidth = 3;
        cx.beginPath();
        cx.ellipse(32, 38, 26, 8, (-18 * Math.PI) / 180, 0, Math.PI * 2);
        cx.stroke();
        cx.beginPath();
        cx.arc(56.7, 30, 4.5, 0, Math.PI * 2);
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
