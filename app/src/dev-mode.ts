type DevEnv = {
  readonly KAS_DEV?: string;
};

/**
 * Developer chrome (Gallery, daemon version text) is off unless `KAS_DEV=1`.
 */
export function isDevMode(env: DevEnv = process.env): boolean {
  return env.KAS_DEV === "1";
}

/**
 * Drops the `fake` provider outside developer mode. Use everywhere a provider list is shown.
 */
export function visibleProviders<T extends { readonly id: string }>(
  list: readonly T[],
  env: DevEnv = process.env,
): T[] {
  if (isDevMode(env)) {
    return [...list];
  }
  return list.filter((item) => item.id !== "fake");
}
