import type { ProviderInfo } from "../../generated";

/**
 * Available rows, same order as `providers`.
 */
export function availableProviders(
  providers: readonly ProviderInfo[],
): ProviderInfo[] {
  return providers.filter((provider) => provider.availability === "available");
}

/**
 * Planned (coming soon) rows, same order as `providers`.
 */
export function plannedProviders(
  providers: readonly ProviderInfo[],
): ProviderInfo[] {
  return providers.filter((provider) => provider.availability === "planned");
}

/**
 * Catalog display name, or `id` when the catalog has no row.
 */
export function displayNameOf(
  id: string,
  providers: readonly ProviderInfo[],
): string {
  const match = providers.find((provider) => provider.id === id);
  if (match == null) {
    return id;
  }
  return match.display_name;
}

/**
 * First letter of a display name for the monogram tile.
 */
export function monogramLetter(displayName: string): string {
  const trimmed = displayName.trim();
  if (trimmed.length === 0) {
    return "?";
  }
  return trimmed.charAt(0).toUpperCase();
}

/**
 * Whether `provider` is listed as planned.
 */
export function isPlannedProvider(
  id: string,
  providers: readonly ProviderInfo[],
): boolean {
  const match = providers.find((provider) => provider.id === id);
  return match?.availability === "planned";
}
