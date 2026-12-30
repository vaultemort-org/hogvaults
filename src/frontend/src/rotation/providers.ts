import { flyProvider } from "./fly";
import { planetscaleProvider } from "./planetscale";
import type { ProviderDefinition, RotationProvider } from "./types";

function registerProvider<TConfig>(
  definition: ProviderDefinition<TConfig>,
): ProviderDefinition<unknown> {
  return definition as ProviderDefinition<unknown>;
}

export const ROTATION_PROVIDERS: Record<RotationProvider, ProviderDefinition<unknown>> = {
  fly: registerProvider(flyProvider),
  planetscale: registerProvider(planetscaleProvider),
};

export const ROTATION_PROVIDER_LIST: ProviderDefinition<unknown>[] =
  Object.values(ROTATION_PROVIDERS);

export const DEFAULT_ROTATION_PROVIDER: ProviderDefinition<unknown> = ROTATION_PROVIDERS.fly;

export function getRotationProvider(id: unknown): ProviderDefinition<unknown> | null {
  if (typeof id !== "string") {
    return null;
  }

  if (Object.prototype.hasOwnProperty.call(ROTATION_PROVIDERS, id)) {
    return ROTATION_PROVIDERS[id as RotationProvider];
  }

  return null;
}
