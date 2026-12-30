import type { ReactElement } from "react";

export type RotationProvider = "fly" | "planetscale";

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

export type RotationConfigDraft = Record<string, string>;

export type RotationMetadata = {
  version: 1;
  provider: RotationProvider;
  credential_path: string;
  config: unknown;
  current: RotationTokenRef | null;
  previous: RotationTokenRef | null;
  pending_revocations: PendingRevocation[];
};

export type RotationCreateRequest = Record<string, unknown> & {
  provider: RotationProvider;
  credential: string;
  name: string;
};

export type RotationRevokeRequest = Record<string, unknown> & {
  provider: RotationProvider;
  credential: string;
  external_id: string;
};

export type CreatedRotatedCredential = {
  secret_value: string;
  external_id: string;
};

export type DraftValidationResult<TConfig> =
  | { ok: true; config: TConfig }
  | { ok: false; error: string };

export type ProviderConfigFieldsProps = {
  draft: RotationConfigDraft;
  onChange: (next: RotationConfigDraft) => void;
};

export type ProviderDefinition<TConfig = unknown> = {
  id: RotationProvider;
  optionLabel: string;
  credentialPrefix: string;
  credentialPlaceholder: string;
  targetLabel: string;
  label: (config: TConfig) => string;
  targetValue: (config: TConfig) => string;
  parseConfig: (raw: unknown) => TConfig | null;
  sameTarget: (a: TConfig, b: TConfig) => boolean;
  buildCreateRequest: (
    config: TConfig,
    credential: string,
    name: string,
  ) => RotationCreateRequest;
  buildRevokeRequest: (
    config: TConfig,
    credential: string,
    externalId: string,
  ) => RotationRevokeRequest;
  manualListCommand: (config: TConfig) => string;
  manualRevokeCommand: (config: TConfig, externalId: string) => string;
  defaultDraft: () => RotationConfigDraft;
  draftFromConfig: (config: TConfig) => RotationConfigDraft;
  validateDraft: (draft: RotationConfigDraft) => DraftValidationResult<TConfig>;
  ConfigFields: (props: ProviderConfigFieldsProps) => ReactElement;
};
