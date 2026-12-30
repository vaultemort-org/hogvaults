import { parseMetadataKey } from "./api";
import {
  DEFAULT_ROTATION_PROVIDER,
  ROTATION_PROVIDERS,
  ROTATION_PROVIDER_LIST,
  getRotationProvider,
} from "./rotation/providers";
import type {
  CreatedRotatedCredential,
  PendingRevocation,
  ProviderDefinition,
  RotationConfigDraft,
  RotationCreateRequest,
  RotationMetadata,
  RotationProvider,
  RotationRevokeRequest,
  RotationTokenRef,
} from "./rotation/types";

export {
  DEFAULT_ROTATION_PROVIDER,
  ROTATION_PROVIDERS,
  ROTATION_PROVIDER_LIST,
  getRotationProvider,
  type CreatedRotatedCredential,
  type PendingRevocation,
  type ProviderDefinition,
  type RotationConfigDraft,
  type RotationCreateRequest,
  type RotationMetadata,
  type RotationProvider,
  type RotationRevokeRequest,
  type RotationTokenRef,
};

export function secretRotationKey(path: string): string {
  return `secret:${path}:rotation`;
}

export function rotationCredentialPrefix(provider: RotationProvider): string {
  return ROTATION_PROVIDERS[provider].credentialPrefix;
}

export function providerLabel(rotation: RotationMetadata): string {
  return ROTATION_PROVIDERS[rotation.provider].label(rotation.config);
}

export function rotationTargetLabel(rotation: RotationMetadata): string {
  return ROTATION_PROVIDERS[rotation.provider].targetLabel;
}

export function rotationTargetValue(rotation: RotationMetadata): string {
  return ROTATION_PROVIDERS[rotation.provider].targetValue(rotation.config);
}

function parseTokenRef(raw: unknown): RotationTokenRef | null {
  if (!raw || typeof raw !== "object") {
    return null;
  }

  const candidate = raw as Partial<RotationTokenRef>;
  if (typeof candidate.external_id !== "string" || !candidate.external_id) {
    return null;
  }

  if (typeof candidate.created_at !== "number" || !Number.isFinite(candidate.created_at)) {
    return null;
  }

  return {
    external_id: candidate.external_id,
    created_at: candidate.created_at,
  };
}

function parsePendingRevocations(raw: unknown): PendingRevocation[] {
  if (!Array.isArray(raw)) {
    return [];
  }

  const result: PendingRevocation[] = [];
  for (const item of raw) {
    if (!item || typeof item !== "object") {
      continue;
    }

    const candidate = item as Partial<PendingRevocation>;
    if (
      typeof candidate.external_id === "string" &&
      candidate.external_id &&
      typeof candidate.created_at === "number" &&
      Number.isFinite(candidate.created_at) &&
      typeof candidate.failed_at === "number" &&
      Number.isFinite(candidate.failed_at) &&
      typeof candidate.error === "string"
    ) {
      result.push({
        external_id: candidate.external_id,
        created_at: candidate.created_at,
        failed_at: candidate.failed_at,
        error: candidate.error,
      });
    }
  }

  return result;
}

export function parseRotationMetadata(raw: string | undefined): RotationMetadata | null {
  if (!raw) {
    return null;
  }

  try {
    const parsed = JSON.parse(raw) as Partial<RotationMetadata>;
    if (!parsed || typeof parsed !== "object" || parsed.version !== 1) {
      return null;
    }

    if (typeof parsed.credential_path !== "string" || !parsed.credential_path.startsWith("/")) {
      return null;
    }

    const provider = getRotationProvider(parsed.provider);
    if (!provider) {
      return null;
    }

    const config = provider.parseConfig(parsed.config);
    if (!config) {
      return null;
    }

    return {
      version: 1,
      provider: provider.id,
      credential_path: parsed.credential_path,
      config,
      current: parseTokenRef(parsed.current),
      previous: parseTokenRef(parsed.previous),
      pending_revocations: parsePendingRevocations(parsed.pending_revocations),
    };
  } catch {
    return null;
  }
}

export function extractSecretRotations(
  metadata: Record<string, string>,
): Record<string, RotationMetadata> {
  const result: Record<string, RotationMetadata> = {};
  for (const [key, value] of Object.entries(metadata)) {
    const parsedKey = parseMetadataKey(key);
    if (parsedKey.kind !== "secret_field" || parsedKey.field !== "rotation") {
      continue;
    }

    const rotation = parseRotationMetadata(value);
    if (rotation) {
      result[parsedKey.path] = rotation;
    }
  }

  return result;
}

export function maintenanceCredentialPaths(
  secrets: Record<string, string>,
  provider: RotationProvider,
): string[] {
  const preferredPrefix = rotationCredentialPrefix(provider);
  const paths = Object.keys(secrets).filter((path) => path.startsWith("/_hogvaults/"));
  paths.sort((a, b) => {
    const aPreferred = a.startsWith(preferredPrefix);
    const bPreferred = b.startsWith(preferredPrefix);
    if (aPreferred && !bPreferred) {
      return -1;
    }

    if (!aPreferred && bPreferred) {
      return 1;
    }

    return a.localeCompare(b);
  });

  return paths;
}

export function manualListCommand(rotation: RotationMetadata): string {
  return ROTATION_PROVIDERS[rotation.provider].manualListCommand(rotation.config);
}

export function manualRevokeCommand(rotation: RotationMetadata, externalId: string): string {
  return ROTATION_PROVIDERS[rotation.provider].manualRevokeCommand(rotation.config, externalId);
}

export function sameRotationTarget(a: RotationMetadata, b: RotationMetadata): boolean {
  if (a.provider !== b.provider) {
    return false;
  }

  return ROTATION_PROVIDERS[a.provider].sameTarget(a.config, b.config);
}

export function buildCreateRequest(
  rotation: RotationMetadata,
  credential: string,
  secretPath: string,
  nowSeconds: number,
): RotationCreateRequest {
  const cleanPath = secretPath.replace(/^\/+/, "").replace(/[^A-Za-z0-9._-]+/g, "-");
  const name = `hogvaults-${cleanPath}-${nowSeconds}`;

  return ROTATION_PROVIDERS[rotation.provider].buildCreateRequest(
    rotation.config,
    credential,
    name,
  );
}

export function buildRevokeRequest(
  rotation: RotationMetadata,
  credential: string,
  externalId: string,
): RotationRevokeRequest {
  return ROTATION_PROVIDERS[rotation.provider].buildRevokeRequest(
    rotation.config,
    credential,
    externalId,
  );
}

export function buildNextRotationState(
  syncedRotation: RotationMetadata,
  created: CreatedRotatedCredential,
  nowSeconds: number,
): { nextRotation: RotationMetadata; expiredPrevious: RotationTokenRef | null } {
  const expiredPrevious = syncedRotation.previous;
  const pending = [...syncedRotation.pending_revocations];
  if (
    expiredPrevious &&
    !pending.some((entry) => entry.external_id === expiredPrevious.external_id)
  ) {
    pending.push({
      external_id: expiredPrevious.external_id,
      created_at: expiredPrevious.created_at,
      failed_at: nowSeconds,
      error: "Pending revocation after rotation.",
    });
  }

  return {
    nextRotation: {
      ...syncedRotation,
      current: {
        external_id: created.external_id,
        created_at: nowSeconds,
      },
      previous: syncedRotation.current,
      pending_revocations: pending,
    },
    expiredPrevious,
  };
}

export function truncateError(message: string, maxLength = 500): string {
  const trimmed = message.trim();
  if (trimmed.length <= maxLength) {
    return trimmed;
  }

  return `${trimmed.slice(0, maxLength)}...`;
}

export type UnclearPublishDecision = "verified" | "rollback" | "fence";

export function classifyUnclearPublish(
  syncedVersion: number,
  checkVersion: number,
  checkRotation: RotationMetadata | null,
  createdExternalId: string,
): UnclearPublishDecision {
  if (
    checkRotation?.current?.external_id === createdExternalId ||
    checkRotation?.previous?.external_id === createdExternalId
  ) {
    return "verified";
  }

  if (checkVersion > syncedVersion) {
    return "rollback";
  }

  return "fence";
}
