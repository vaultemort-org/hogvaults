import type { ReactElement } from "react";

import type {
  DraftValidationResult,
  ProviderConfigFieldsProps,
  ProviderDefinition,
  RotationConfigDraft,
  RotationCreateRequest,
  RotationRevokeRequest,
} from "./types";

export type FlyRotationConfig = {
  app: string;
  expiry_hours: number | null;
};

function parseConfig(raw: unknown): FlyRotationConfig | null {
  if (!raw || typeof raw !== "object") {
    return null;
  }

  const candidate = raw as Partial<FlyRotationConfig>;
  if (typeof candidate.app !== "string" || !candidate.app.trim()) {
    return null;
  }

  let expiryHours: number | null = null;
  if (
    typeof candidate.expiry_hours === "number" &&
    Number.isInteger(candidate.expiry_hours) &&
    candidate.expiry_hours > 0
  ) {
    expiryHours = candidate.expiry_hours;
  }

  return {
    app: candidate.app,
    expiry_hours: expiryHours,
  };
}

function defaultDraft(): RotationConfigDraft {
  return {
    app: "",
    expiry_hours: "",
  };
}

function draftFromConfig(config: FlyRotationConfig): RotationConfigDraft {
  let expiryHours = "";
  if (config.expiry_hours) {
    expiryHours = String(config.expiry_hours);
  }

  return {
    app: config.app,
    expiry_hours: expiryHours,
  };
}

function validateDraft(draft: RotationConfigDraft): DraftValidationResult<FlyRotationConfig> {
  const app = (draft.app ?? "").trim();
  if (!app) {
    return { ok: false, error: "Fly.io app name is required for rotation." };
  }

  let expiryHours: number | null = null;
  const rawExpiry = (draft.expiry_hours ?? "").trim();
  if (rawExpiry) {
    const parsed = Number(rawExpiry);
    if (!Number.isInteger(parsed) || parsed <= 0) {
      return { ok: false, error: "Expiry hours must be a positive whole number." };
    }

    expiryHours = parsed;
  }

  return {
    ok: true,
    config: { app, expiry_hours: expiryHours },
  };
}

function buildCreateRequest(
  config: FlyRotationConfig,
  credential: string,
  name: string,
): RotationCreateRequest {
  return {
    provider: "fly",
    credential,
    app: config.app,
    name,
    expiry_hours: config.expiry_hours,
  };
}

function buildRevokeRequest(
  _config: FlyRotationConfig,
  credential: string,
  externalId: string,
): RotationRevokeRequest {
  return {
    provider: "fly",
    credential,
    external_id: externalId,
  };
}

function FlyConfigFields({ draft, onChange }: ProviderConfigFieldsProps): ReactElement {
  return (
    <>
      <label>
        Fly.io app name
        <input
          required
          spellCheck={false}
          placeholder="hogvaults-prod"
          value={draft.app ?? ""}
          onChange={(event) => onChange({ ...draft, app: event.target.value })}
        />
      </label>
      <label>
        Token expiry in hours (optional)
        <input
          type="number"
          min={1}
          placeholder="Default (20 years)"
          value={draft.expiry_hours ?? ""}
          onChange={(event) => onChange({ ...draft, expiry_hours: event.target.value })}
        />
      </label>
    </>
  );
}

export const flyProvider: ProviderDefinition<FlyRotationConfig> = {
  id: "fly",
  optionLabel: "Fly.io deploy token",
  credentialPrefix: "/_hogvaults/fly.io/",
  credentialPlaceholder: "/_hogvaults/fly.io/personal",
  targetLabel: "Target app",
  label: () => "Fly.io deploy token",
  targetValue: (config) => config.app,
  parseConfig,
  sameTarget: (a, b) => a.app === b.app,
  buildCreateRequest,
  buildRevokeRequest,
  manualListCommand: (config) => `fly tokens list -a ${config.app}`,
  manualRevokeCommand: (_config, externalId) => `fly tokens revoke ${externalId}`,
  defaultDraft,
  draftFromConfig,
  validateDraft,
  ConfigFields: FlyConfigFields,
};
