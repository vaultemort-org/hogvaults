export type SavedConnection = {
  name: string;
  token: string;
  peers: string[];
};

export type SavedConnections = {
  names: () => Promise<string[]>;
  read: (name: string) => Promise<SavedConnection>;
  save: (connection: SavedConnection) => Promise<void>;
  forget: (name: string) => Promise<void>;
};

export type ExternalHttpRequest = {
  method: string;
  url: string;
  headers: Record<string, string>;
  body: string;
};

export type ExternalHttpResponse = {
  status: number;
  body: string;
};

export type ExternalHttpContext = {
  signAdminRequest: (action: string, payload: string) => Promise<string>;
};

export type ExternalHttpTransport = {
  send: (
    request: ExternalHttpRequest,
    context: ExternalHttpContext,
  ) => Promise<ExternalHttpResponse>;
};

export type Features = {
  persistentNodes: boolean;
  savedConnections: SavedConnections | null;
  externalHttp: ExternalHttpTransport;
  saveFile: (fileName: string, content: string) => Promise<boolean>;
};

// Other builds can swap this module at build time to turn features on or off.
export const features: Features = {
  persistentNodes: true,
  savedConnections: null,
  externalHttp: {
    send: sendViaProxy,
  },
  saveFile: downloadFile,
};

const utf8Encoder = new TextEncoder();

function lengthPrefixed(value: string): string {
  return `${utf8Encoder.encode(value).length}:${value}`;
}

// Must match canonical_request_hash in src/backend/usecases/proxyExternalRequest/validator.rs.
async function proxySigningPayload(request: ExternalHttpRequest): Promise<string> {
  const headers: [string, string][] = [];
  for (const [name, value] of Object.entries(request.headers)) {
    headers.push([name.toLowerCase(), value]);
  }
  headers.sort((a, b) => {
    if (a[0] < b[0]) {
      return -1;
    }

    if (a[0] > b[0]) {
      return 1;
    }

    if (a[1] < b[1]) {
      return -1;
    }

    if (a[1] > b[1]) {
      return 1;
    }

    return 0;
  });

  const parts = [
    lengthPrefixed(request.method),
    lengthPrefixed(request.url),
    String(headers.length),
  ];
  for (const [name, value] of headers) {
    parts.push(`${lengthPrefixed(name)}=${lengthPrefixed(value)}`);
  }
  parts.push(lengthPrefixed(request.body));

  const bytes = utf8Encoder.encode(parts.join("\n"));
  const digest = await crypto.subtle.digest("SHA-256", bytes);
  const view = new Uint8Array(digest);
  let hex = "";
  for (const byte of view) {
    hex += byte.toString(16).padStart(2, "0");
  }

  return hex;
}

async function sendViaProxy(
  request: ExternalHttpRequest,
  context: ExternalHttpContext,
): Promise<ExternalHttpResponse> {
  const payload = await proxySigningPayload(request);
  const authHeader = await context.signAdminRequest("proxy_external_request", payload);

  const response = await fetch("/api/proxy", {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      "x-hogvaults-auth": authHeader,
    },
    body: JSON.stringify(request),
  });

  const text = await response.text();
  let parsed: Record<string, unknown> | null = null;
  if (text) {
    try {
      parsed = JSON.parse(text) as Record<string, unknown>;
    } catch {
      parsed = null;
    }
  }

  if (!response.ok) {
    let message = `Request failed (${response.status})`;
    if (typeof parsed?.error === "string") {
      message = parsed.error;
    }

    const error = new Error(message) as Error & { status?: number };
    error.status = response.status;
    throw error;
  }

  if (!parsed || typeof parsed.status !== "number" || typeof parsed.body !== "string") {
    throw new Error("Proxy returned an invalid response.");
  }

  return {
    status: parsed.status,
    body: parsed.body,
  };
}

async function downloadFile(fileName: string, content: string) {
  const blob = new Blob([content], { type: "application/json" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = fileName;
  link.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 0);

  return true;
}
