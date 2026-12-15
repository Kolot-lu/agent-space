import { Canvas, Text, View, token } from "nsh";
import { cachedPath } from "../cached-path";
import { logoMark, markFill } from "./logo-marks";
import { monogramLetter } from "./provider-groups";

export type ProviderLogoSize = 16 | 20 | 32;

export type ProviderLogoProps = {
  readonly provider: string;
  readonly size: ProviderLogoSize;
  readonly displayName: string;
  readonly testID?: string;
};

const TILE_RADIUS: Record<ProviderLogoSize, number> = {
  16: 4,
  20: 5,
  32: 8,
};

const GLYPH: Record<ProviderLogoSize, number> = {
  16: 10,
  20: 12,
  32: 18,
};

const MONO_PX: Record<ProviderLogoSize, number> = {
  16: 10,
  20: 11,
  32: 15,
};

const GRID = 24;

/**
 * Neutral tile with a brand mark, or a monogram when none is vendored.
 * Reads `provider` inside JSX so the mark follows the selected value.
 */
export function ProviderLogo(props: ProviderLogoProps) {
  return (
    <View
      testID={props.testID}
      accessibilityLabel={props.displayName}
      role="image"
      class="items-center justify-center flex-none border-[0.5px] border-border bg-surface-3"
      style={{
        width: props.size,
        height: props.size,
        borderRadius: TILE_RADIUS[props.size],
      }}
    >
      <Each of={[props.provider]}>
        {(provider) => (
          <LogoGlyph
            provider={provider()}
            size={props.size}
            displayName={props.displayName}
          />
        )}
      </Each>
    </View>
  );
}

function LogoGlyph(props: {
  readonly provider: string;
  readonly size: ProviderLogoSize;
  readonly displayName: string;
}) {
  const mark = logoMark(props.provider);
  return (
    <View class="items-center justify-center">
      <If when={mark == null}>
        <Monogram size={props.size} letter={monogramLetter(props.displayName)} />
      </If>
      <If when={mark != null}>
        <BrandGlyph
          size={props.size}
          d={mark?.d ?? ""}
          paint={mark == null ? "#000000" : markFill(mark)}
          monochrome={mark?.monochrome === true}
        />
      </If>
    </View>
  );
}

function BrandGlyph(props: {
  readonly size: ProviderLogoSize;
  readonly d: string;
  readonly paint: string;
  readonly monochrome: boolean;
}) {
  const glyph = GLYPH[props.size];
  const inset = (props.size - glyph) / 2;
  return (
    <Canvas
      accessibilityElementsHidden
      importantForAccessibility="no"
      style={{ width: props.size, height: props.size }}
      draw={(cx) => {
        const fill = props.monochrome ? token("foreground") : props.paint;
        if (typeof fill !== "string") {
          return;
        }
        cx.translate(inset, inset);
        cx.scale(glyph / GRID, glyph / GRID);
        cx.fillStyle = fill;
        cx.fill(cachedPath(props.d));
      }}
    />
  );
}

function Monogram(props: { readonly size: ProviderLogoSize; readonly letter: string }) {
  return (
    <Text
      class="font-bold text-fg-2"
      style={{ fontSize: MONO_PX[props.size], lineHeight: props.size }}
    >
      {props.letter}
    </Text>
  );
}
