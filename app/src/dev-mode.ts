type DevEnv = {
  readonly KAS_DEV?: string;
};

/**
 * Developer chrome (Gallery, daemon version text) is off unless `KAS_DEV=1`.
 */
export function isDevMode(env: DevEnv = process.env): boolean {
  return env.KAS_DEV === "1";
}
