import type { ReactElement } from "react";

import type {
  DraftValidationResult,
  ProviderConfigFieldsProps,
  ProviderDefinition,
  RotationConfigDraft,
  RotationCreateRequest,
  RotationRevokeRequest,
} from "./types";

export type PlanetscaleEngine = "postgres" | "mysql";

export type PlanetscaleRotationConfig = {
  engine: PlanetscaleEngine;
  organization: string;
  database: string;
  branch: string;
  role: string | null;
  inherited_roles: string[];
  ttl_seconds: number | null;
  uri_query: string | null;
  successor: string | null;
};

const DEFAULT_INHERITED_ROLES = "pg_read_all_data, pg_write_all_data";
const DEFAULT_MYSQL_ROLE = "readwriter";

function parseEngine(value: string | undefined): PlanetscaleEngine {
  if (value === "mysql") {
    return "mysql";
  }

  return "postgres";
}

function label(config: PlanetscaleRotationConfig): string {
  if (config.engine === "mysql") {
    return "PlanetScale MySQL password";
  }

  return "PlanetScale Postgres role";
}

function targetValue(config: PlanetscaleRotationConfig): string {
  return `${config.organization}/${config.database} (${config.branch})`;
}

function parseConfig(raw: unknown): PlanetscaleRotationConfig | null {
  if (!raw || typeof raw !== "object") {
    return null;
  }

  const candidate = raw as Partial<PlanetscaleRotationConfig>;
  if (candidate.engine !== "postgres" && candidate.engine !== "mysql") {
    return null;
  }

  if (
    typeof candidate.organization !== "string" ||
    !candidate.organization.trim() ||
    typeof candidate.database !== "string" ||
    !candidate.database.trim() ||
    typeof candidate.branch !== "string" ||
    !candidate.branch.trim()
  ) {
    return null;
  }

  let ttlSeconds: number | null = null;
  if (
    typeof candidate.ttl_seconds === "number" &&
    Number.isInteger(candidate.ttl_seconds) &&
    candidate.ttl_seconds > 0
  ) {
    ttlSeconds = candidate.ttl_seconds;
  }

  let role: string | null = null;
  if (typeof candidate.role === "string" && candidate.role.trim()) {
    role = candidate.role.trim();
  }

  const inheritedRoles: string[] = [];
  if (Array.isArray(candidate.inherited_roles)) {
    for (const item of candidate.inherited_roles) {
      if (typeof item === "string" && item.trim()) {
        inheritedRoles.push(item.trim());
      }
    }
  }

  let uriQuery: string | null = null;
  if (typeof candidate.uri_query === "string" && candidate.uri_query.trim()) {
    uriQuery = candidate.uri_query.trim();
  }

  let successor: string | null = null;
  if (typeof candidate.successor === "string" && candidate.successor.trim()) {
    successor = candidate.successor.trim();
  }

  return {
    engine: candidate.engine,
    organization: candidate.organization.trim(),
    database: candidate.database.trim(),
    branch: candidate.branch.trim(),
    role,
    inherited_roles: inheritedRoles,
    ttl_seconds: ttlSeconds,
    uri_query: uriQuery,
    successor,
  };
}

function sameTarget(a: PlanetscaleRotationConfig, b: PlanetscaleRotationConfig): boolean {
  return (
    a.engine === b.engine &&
    a.organization === b.organization &&
    a.database === b.database &&
    a.branch === b.branch
  );
}

function defaultDraft(): RotationConfigDraft {
  return {
    engine: "postgres",
    organization: "",
    database: "",
    branch: "main",
    role: DEFAULT_MYSQL_ROLE,
    inherited_roles: DEFAULT_INHERITED_ROLES,
    ttl_seconds: "",
    uri_query: "",
    successor: "",
  };
}

function draftFromConfig(config: PlanetscaleRotationConfig): RotationConfigDraft {
  let ttlSeconds = "";
  if (config.ttl_seconds) {
    ttlSeconds = String(config.ttl_seconds);
  }

  return {
    engine: config.engine,
    organization: config.organization,
    database: config.database,
    branch: config.branch,
    role: config.role ?? DEFAULT_MYSQL_ROLE,
    inherited_roles: config.inherited_roles.join(", "),
    ttl_seconds: ttlSeconds,
    uri_query: config.uri_query ?? "",
    successor: config.successor ?? "",
  };
}

function validateDraft(
  draft: RotationConfigDraft,
): DraftValidationResult<PlanetscaleRotationConfig> {
  const engine = parseEngine(draft.engine);

  const organization = (draft.organization ?? "").trim();
  if (!organization) {
    return { ok: false, error: "PlanetScale organization is required." };
  }

  const database = (draft.database ?? "").trim();
  if (!database) {
    return { ok: false, error: "PlanetScale database name is required." };
  }

  const branch = (draft.branch ?? "").trim();
  if (!branch) {
    return { ok: false, error: "PlanetScale branch name is required." };
  }

  let ttlSeconds: number | null = null;
  const rawTtl = (draft.ttl_seconds ?? "").trim();
  if (rawTtl) {
    const parsed = Number(rawTtl);
    if (!Number.isInteger(parsed) || parsed <= 0) {
      return { ok: false, error: "TTL seconds must be a positive whole number." };
    }

    ttlSeconds = parsed;
  }

  const inheritedRoles: string[] = [];
  if (engine === "postgres") {
    for (const item of (draft.inherited_roles ?? "").split(",")) {
      const trimmed = item.trim();
      if (trimmed) {
        inheritedRoles.push(trimmed);
      }
    }
  }

  let role: string | null = null;
  if (engine === "mysql") {
    role = draft.role || DEFAULT_MYSQL_ROLE;
  }

  let uriQuery: string | null = null;
  const trimmedQuery = (draft.uri_query ?? "").trim();
  if (trimmedQuery) {
    if (/[\s#\x00-\x1f\x7f]/.test(trimmedQuery)) {
      return {
        ok: false,
        error: "URI query parameters cannot contain spaces, '#', or control characters.",
      };
    }

    uriQuery = trimmedQuery;
  }

  let successor: string | null = null;
  if (engine === "postgres") {
    const trimmedSuccessor = (draft.successor ?? "").trim();
    if (trimmedSuccessor) {
      successor = trimmedSuccessor;
    }
  }

  return {
    ok: true,
    config: {
      engine,
      organization,
      database,
      branch,
      role,
      inherited_roles: inheritedRoles,
      ttl_seconds: ttlSeconds,
      uri_query: uriQuery,
      successor,
    },
  };
}

function buildCreateRequest(
  config: PlanetscaleRotationConfig,
  credential: string,
  name: string,
): RotationCreateRequest {
  return {
    provider: "planetscale",
    credential,
    engine: config.engine,
    organization: config.organization,
    database: config.database,
    branch: config.branch,
    name,
    role: config.role,
    inherited_roles: config.inherited_roles,
    ttl_seconds: config.ttl_seconds,
    uri_query: config.uri_query,
  };
}

function buildRevokeRequest(
  config: PlanetscaleRotationConfig,
  credential: string,
  externalId: string,
): RotationRevokeRequest {
  return {
    provider: "planetscale",
    credential,
    engine: config.engine,
    organization: config.organization,
    database: config.database,
    branch: config.branch,
    external_id: externalId,
    successor: config.successor,
  };
}

function manualListCommand(config: PlanetscaleRotationConfig): string {
  if (config.engine === "mysql") {
    return `pscale password list ${config.database} ${config.branch} --org ${config.organization}`;
  }

  return `pscale role list ${config.database} ${config.branch} --org ${config.organization}`;
}

function manualRevokeCommand(config: PlanetscaleRotationConfig, externalId: string): string {
  if (config.engine === "mysql") {
    return `pscale password delete ${config.database} ${config.branch} ${externalId} --org ${config.organization}`;
  }

  let command = `pscale role delete ${config.database} ${config.branch} ${externalId} --org ${config.organization}`;
  if (config.successor) {
    command = `${command} --successor ${config.successor}`;
  }

  return command;
}

function PlanetscaleConfigFields({ draft, onChange }: ProviderConfigFieldsProps): ReactElement {
  const engine = parseEngine(draft.engine);

  return (
    <>
      <label>
        Database engine
        <select
          value={engine}
          onChange={(event) => onChange({ ...draft, engine: event.target.value })}
        >
          <option value="postgres">PostgreSQL (Role)</option>
          <option value="mysql">MySQL / Vitess (Branch Password)</option>
        </select>
      </label>
      <label>
        Organization
        <input
          required
          spellCheck={false}
          placeholder="my-org"
          value={draft.organization ?? ""}
          onChange={(event) => onChange({ ...draft, organization: event.target.value })}
        />
      </label>
      <label>
        Database
        <input
          required
          spellCheck={false}
          placeholder="app-production"
          value={draft.database ?? ""}
          onChange={(event) => onChange({ ...draft, database: event.target.value })}
        />
      </label>
      <label>
        Branch
        <input
          required
          spellCheck={false}
          placeholder="main"
          value={draft.branch ?? "main"}
          onChange={(event) => onChange({ ...draft, branch: event.target.value })}
        />
      </label>
      {engine === "postgres" ? (
        <>
          <label>
            Inherited roles (optional, comma-separated)
            <input
              spellCheck={false}
              placeholder="pg_read_all_data, pg_write_all_data"
              value={draft.inherited_roles ?? ""}
              onChange={(event) => onChange({ ...draft, inherited_roles: event.target.value })}
            />
          </label>
          <label>
            Successor role on revoke (optional)
            <input
              spellCheck={false}
              placeholder="postgres"
              value={draft.successor ?? ""}
              onChange={(event) => onChange({ ...draft, successor: event.target.value })}
            />
          </label>
        </>
      ) : (
        <label>
          Role
          <select
            value={draft.role ?? DEFAULT_MYSQL_ROLE}
            onChange={(event) => onChange({ ...draft, role: event.target.value })}
          >
            <option value="readwriter">readwriter</option>
            <option value="reader">reader</option>
            <option value="writer">writer</option>
            <option value="admin">admin</option>
          </select>
        </label>
      )}
      <label>
        Credential TTL in seconds (optional)
        <input
          type="number"
          min={1}
          placeholder="Default (no TTL)"
          value={draft.ttl_seconds ?? ""}
          onChange={(event) => onChange({ ...draft, ttl_seconds: event.target.value })}
        />
      </label>
      <label>
        URI query parameters (optional)
        <input
          spellCheck={false}
          placeholder={engine === "mysql" ? "sslaccept=strict" : "sslmode=verify-full"}
          value={draft.uri_query ?? ""}
          onChange={(event) => onChange({ ...draft, uri_query: event.target.value })}
        />
      </label>
    </>
  );
}

export const planetscaleProvider: ProviderDefinition<PlanetscaleRotationConfig> = {
  id: "planetscale",
  optionLabel: "PlanetScale database credential",
  credentialPrefix: "/_hogvaults/planetscale/",
  credentialPlaceholder: "/_hogvaults/planetscale/service-token",
  targetLabel: "Target database",
  label,
  targetValue,
  parseConfig,
  sameTarget,
  buildCreateRequest,
  buildRevokeRequest,
  manualListCommand,
  manualRevokeCommand,
  defaultDraft,
  draftFromConfig,
  validateDraft,
  ConfigFields: PlanetscaleConfigFields,
};
