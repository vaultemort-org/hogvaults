export type SecretValues = Record<string, string>;
export type SecretField = { name: string; value: string };

export class VaultError extends Error {
  constructor(public status: number, message: string) {
    super(message);
  }
}

export async function vaultRequest(
  path: string,
  token = "",
  options: RequestInit = {},
) {
  return jsonRequest(`/api/vault/${path}`, token, options);
}

export async function jsonRequest(url: string, token: string, options: RequestInit = {}) {
  const headers = new Headers(options.headers);
  headers.set("Content-Type", "application/json");
  if (token) headers.set("X-Vault-Token", token);

  const response = await fetch(url, {
    ...options,
    headers,
    cache: "no-store",
    credentials: "omit",
    redirect: "error",
  });

  if (response.status === 204) return null;

  const payload = await response.json().catch(() => null);
  if (!response.ok) {
    throw new VaultError(
      response.status,
      payload?.errors?.join(", ") || `Vault returned HTTP ${response.status}`,
    );
  }
  return payload;
}

export function validatePathSegment(value: string) {
  if (!/^[a-z0-9][a-z0-9_-]{0,62}$/.test(value)) {
    throw new Error("Use 1–63 lowercase letters, numbers, hyphens, or underscores.");
  }
  return value;
}

export function fieldsToValues(fields: SecretField[]): SecretValues {
  const values: SecretValues = Object.create(null);
  for (const field of fields) {
    if (!field.name.trim()) throw new Error("Every secret needs a name.");
    if (Object.hasOwn(values, field.name)) {
      throw new Error(`Duplicate secret name: ${field.name}`);
    }
    values[field.name] = field.value;
  }
  return values;
}

export function parseSecretJson(text: string): SecretField[] {
  const parsed: unknown = JSON.parse(text);
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
    throw new Error("Paste a JSON object containing string values.");
  }

  return Object.entries(parsed).map(([name, value]) => {
    if (typeof value !== "string") {
      throw new Error(`"${name}" must contain text, not a number, object, or boolean.`);
    }
    return { name, value };
  });
}

export function applicationPolicy(app: string) {
  validatePathSegment(app);
  return `path "apps/data/${app}" {
  capabilities = ["read"]
}
path "auth/token/lookup-self" {
  capabilities = ["read"]
}
path "auth/token/renew-self" {
  capabilities = ["update"]
}
`;
}
