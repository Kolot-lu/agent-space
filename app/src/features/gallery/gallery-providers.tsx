import { Text, View } from "nsh";
import { SAMPLE_CATALOG_PROVIDERS } from "../settings/sample-models";
import { ProviderCard, SAMPLE_SETUP_STATUSES } from "../providers";
import { ProviderLogo, ProviderSelect } from "../../ui";
import { GallerySection } from "./gallery-section";

type StringSignal = { (): string; set(value: string): void };
type BoolSignal = { (): boolean; set(value: boolean): void };

const GALLERY_CARD_STATES = [
  "not_installed",
  "installing",
  "found",
  "needs_sign_in",
  "signing_in",
  "ready",
  "problem",
] as const;

export function GalleryProvidersSection(props: {
  readonly provider: StringSignal;
  readonly selectOpen: BoolSignal;
}) {
  return (
    <GallerySection title="Providers">
      <View class="gap-3">
        <Each of={[...SAMPLE_CATALOG_PROVIDERS]}>
          {(row) => (
            <View class="flex-row items-center gap-3">
              <Text class="w-[160px] text-[12px] text-muted-foreground truncate">
                {row().display_name}
              </Text>
              <ProviderLogo provider={row().id} size={16} displayName={row().display_name} />
              <ProviderLogo provider={row().id} size={20} displayName={row().display_name} />
              <ProviderLogo provider={row().id} size={32} displayName={row().display_name} />
            </View>
          )}
        </Each>
        <View class="flex-row flex-wrap gap-4 items-start">
          <View class="w-[280px]">
            <ProviderSelect
              label="Ready"
              value="claude"
              providers={SAMPLE_CATALOG_PROVIDERS}
              onChange={() => undefined}
              testID="gallery-provider-ready"
            />
          </View>
          <View class="w-[280px]">
            <ProviderSelect
              label="Not set up"
              value="cursor"
              providers={SAMPLE_CATALOG_PROVIDERS}
              isReady={() => false}
              onChange={() => undefined}
              testID="gallery-provider-not-set-up"
            />
          </View>
          <View class="w-[280px]">
            <ProviderSelect
              label="Open"
              value={props.provider()}
              providers={SAMPLE_CATALOG_PROVIDERS}
              open={props.selectOpen()}
              onOpenChange={(open) => props.selectOpen.set(open)}
              onChange={(id) => props.provider.set(id)}
              testID="gallery-provider-open"
            />
          </View>
        </View>
      </View>
    </GallerySection>
  );
}

export function GalleryProviderCardsSection() {
  return (
    <GallerySection title="ProviderCard states">
      <View class="flex-row flex-wrap gap-3">
        <Each of={[...GALLERY_CARD_STATES]}>
          {(state) => (
            <View class="w-[300px]">
              <ProviderCard
                status={SAMPLE_SETUP_STATUSES[state()]!}
                models={state() === "ready" ? ["opus", "sonnet"] : undefined}
                testID={`gallery-card-${state()}`}
                onInstall={() => undefined}
                onCancelInstall={() => undefined}
                onUseBinary={() => undefined}
                onSignIn={() => undefined}
                onApiKey={() => undefined}
                onReopen={() => undefined}
                onCancelSignIn={() => undefined}
                onManage={() => undefined}
                onFix={() => undefined}
              />
            </View>
          )}
        </Each>
        <View class="w-[180px]">
          <ProviderCard
            status={{ provider: "codex", state: "not_installed", found: [] }}
            comingSoon
            testID="gallery-card-coming-soon"
          />
        </View>
      </View>
    </GallerySection>
  );
}
