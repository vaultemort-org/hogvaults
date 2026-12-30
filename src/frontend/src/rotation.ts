import { parseMetadataKey } from "./api";

export type RotationProvider = "fly";

export type FlyRotationConfig = {
  app: string;
  expiry_hours: number | null;
};

export type RotationTokenRef = {
  external_id: string;
  created_at: number;
};

export type PendingRevocation = {
  external_id: string;
  created_at: number;
  failed_at: number;
  error: string;
};

export type RotationMetadata = {
  version: 1;
  provider: RotationProvider;
  credential_path: string;
  config: FlyRotationConfig;
  current: RotationTokenRef | null;
  previous: RotationTokenRef | null;
  pending_revocations: PendingRevocation[];
};

export type RotationCreateRequest = {
  provider: "fly";
  credential: string;
  app: string;
  name: string;
  expiry_hours: number | null;
};

export type RotationRevokeRequest = {
  provider: "fly";
  credential: string;
  external_id: string;
};

export type CreatedRotatedCredential = {
  secret_value: string;
  external_id: string;
};

export function secretRotationKey(path: string): string {
  return `secret:${path}:rotation`;
}

export function rotationCredentialPrefix(_provider: RotationProvider): string {
  return "/_hogvaults/fly.io/";
}

export function providerLabel(_provider: RotationProvider): string {
  return "Fly.io deploy token";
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

function parsePendingRevocation(raw: unknown): PendingRevocation | null {
  if (!raw || typeof raw !== "object") {
    return null;
  }

  const candidate = raw as Partial<PendingRevocation>;
  if (typeof candidate.external_id !== "string" || !candidate.external_id) {
    return null;
  }

  if (typeof candidate.created_at !== "number" || !Number.isFinite(candidate.created_at)) {
    return null;
  }

  if (typeof candidate.failed_at !== "number" || !Number.isFinite(candidate.failed_at)) {
    return null;
  }

  if (typeof candidate.error !== "string") {
    return null;
  }

  return {
    external_id: candidate.external_id,
    created_at: candidate.created_at,
    failed_at: candidate.failed_at,
    error: candidate.error,
  };
}

export function parseRotationMetadata(raw: string | undefined): RotationMetadata | null {
  if (!raw) {
    return null;
  }

  try {
    const parsed = JSON.parse(raw) as Partial<RotationMetadata>;
    if (
      parsed.version !== 1 ||
      parsed.provider !== "fly" ||
      typeof parsed.credential_path !== "string" ||
      !parsed.config ||
      typeof parsed.config.app !== "string"
    ) {
      return null;
    }

    let expiryHours: number | null = null;
    if (
      typeof parsed.config.expiry_hours === "number" &&
      Number.isInteger(parsed.config.expiry_hours) &&
      parsed.config.expiry_hours > 0
    ) {
      expiryHours = parsed.config.expiry_hours;
    }

    const pending: PendingRevocation[] = [];
    if (Array.isArray(parsed.pending_revocations)) {
      for (const item of parsed.pending_revocations) {
        const valid = parsePendingRevocation(item);
        if (valid) {
          pending.push(valid);
        }
      }
    }

    return {
      version: 1,
      provider: "fly",
      credential_path: parsed.credential_path,
      config: {
        app: parsed.config.app,
        expiry_hours: expiryHours,
      },
      current: parseTokenRef(parsed.current),
      previous: parseTokenRef(parsed.previous),
      pending_revocations: pending,
    };
  } catch {
    return null;
  }
}

export function extractSecretRotations(
  metadata: Record<string, string>,
): Record<string, RotationMetadata> {
  const rotations: Record<string, RotationMetadata> = {};
  for (const [key, value] of Object.entries(metadata)) {
    const parsed = parseMetadataKey(key);
    if (parsed.kind !== "secret_field" || parsed.field !== "rotation") {
      continue;
    }

    const rotation = parseRotationMetadata(value);
    if (rotation) {
      rotations[parsed.path] = rotation;
    }
  }

  return rotations;
}

export function maintenanceCredentialPaths(
  secrets: Record<string, string>,
  provider: RotationProvider,
): string[] {
  const prefix = rotationCredentialPrefix(provider);
  const matching: string[] = [];
  const others: string[] = [];

  for (const path of Object.keys(secrets).sort()) {
    if (path.startsWith(prefix)) {
      matching.push(path);
    } else if (path.startsWith("/_hogvaults/")) {
      others.push(path);
    }
  }

  return [...matching, ...others];
}

export function manualRevokeCommand(_rotation: RotationMetadata, externalId: string): string {
  return `fly tokens revoke ${externalId}`;
}

export function buildCreateRequest(
  rotation: RotationMetadata,
  credential: string,
  secretPath: string,
  nowSeconds: number,
): RotationCreateRequest {
  const cleanPath = secretPath.replace(/^\/+/, "").replace(/[^A-Za-z0-9._-]+/g, "-");
  return {
    provider: "fly",
    credential,
    app: rotation.config.app,
    name: `hogvaults-${cleanPath}-${nowSeconds}`,
    expiry_hours: rotation.config.expiry_hours,
  };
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
