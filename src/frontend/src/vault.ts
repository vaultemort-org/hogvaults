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
