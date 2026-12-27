import initWasm, {
  fetch_vault as wasmFetchVault,
  check_nodes_status as wasmCheckNodesStatus,
  member_id as wasmMemberId,
  generate_member as wasmGenerateMember,
  publish_changes as wasmPublishChanges,
  read_active_vault as wasmReadActiveVault,
  reconnect_node as wasmReconnectNode,
  sign_admin_request as wasmSignAdminRequest,
  start_node as wasmStartNode,
  stop_node as wasmStopNode,
} from "./wasm/hogvaults_wasm";
import { features } from "./features";

export type VaultData = {
  session_member_id: string;
  root_id: string;
  admin_ids: string[];
  is_admin: boolean;
  vault_id: string;
  admins_version: number;
  version: number;
  secrets: Record<string, string>;
  members: Record<string, string[]>;
  labels: Record<string, string>;
  encrypted_vault: string;
  persistent_node_ids: string[];
};

export type PublishResult = {
  vault_id: string;
  admins_version: number;
  version: number;
};

export type GeneratedMember = {
  id: string;
  token: string;
};

export type GenerateMemberOptions = {
  peerWithAdmin: boolean;
  peerWithPersistentNodes: boolean;
};

export type QueuedChange = QueuedChangeInput & { uid: string };

export type QueuedChangeInput =
  | { type: "set"; color: "add" | "update"; path: string; value: string }
  | { type: "delete"; color: "remove"; path: string }
  | { type: "set_label"; color: "update"; id: string; label: string }
  | { type: "remove_label"; color: "update"; id: string }
  | { type: "add_member"; color: "add"; path: string; id: string }
  | { type: "remove_member"; color: "remove"; path: string; id: string };

export type SecretRowState = "unchanged" | "added" | "modified" | "deleted";
export type MemberRowState = "unchanged" | "added" | "removed";

export type NodeStatus = {
  state: "online" | "offline";
  checkedAt: number;
  lastOnlineAt: number | null;
};

export type EffectiveVault = {
  labels: Record<string, string>;
  secrets: Record<string, string>;
  secretStates: Record<string, SecretRowState>;
  members: Record<string, string[]>;
  memberStates: Record<string, MemberRowState>;
};

export class ApiClientError extends Error {
  status: number;
  code: string;

  constructor(status: number, code: string, message: string) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

export function errorMessage(error: unknown, fallback: string): string {
  if (error instanceof Error && error.message) {
    return error.message;
  }
  return fallback;
}

let wasmInitPromise: Promise<unknown> | null = null;

async function ensureWasm(): Promise<void> {
  if (!wasmInitPromise) {
    wasmInitPromise = initWasm();
  }
  await wasmInitPromise;
}

function toWasmClientError(error: unknown): ApiClientError {
  if (error instanceof ApiClientError) {
    return error;
  }

  let raw: string;
  if (typeof error === "string") {
    raw = error;
  } else if (error instanceof Error) {
    raw = error.message;
  } else {
    raw = String(error);
  }

  try {
    const parsed = JSON.parse(raw) as { status?: number; code?: string; message?: string };
    if (typeof parsed.message === "string") {
      const status = typeof parsed.status === "number" ? parsed.status : 500;
      const code = typeof parsed.code === "string" ? parsed.code : "internal_error";
      return new ApiClientError(status, code, parsed.message);
    }
  } catch {
  }

  return new ApiClientError(500, "internal_error", raw || "Operation failed.");
}

export function parsePeerIds(raw: string): { peerIds: string[]; hasInvalid: boolean } {
  const seen = new Set<string>();
  const peerIds: string[] = [];

  for (const part of raw.trim().split(/[\s,]+/)) {
    const id = part.toLowerCase();
    if (!id) {
      continue;
    }
    if (!/^[0-9a-f]{64}$/.test(id)) {
      return { peerIds: [], hasInvalid: true };
    }
    if (!seen.has(id)) {
      seen.add(id);
      peerIds.push(id);
    }
  }

  return { peerIds, hasInvalid: false };
}

function uniqueRemotePeers(peerGroups: string[][], sessionMemberId: string): string[] {
  const peers = new Set<string>();
  for (const group of peerGroups) {
    for (const id of group) {
      if (id !== sessionMemberId) {
        peers.add(id);
      }
    }
  }

  return Array.from(peers);
}

async function signedNodeRequest<T>(
  path: string,
  token: string,
  action: string,
  payload: string,
  options: { method?: string; body?: unknown; extraPeers?: string[] } = {},
): Promise<T> {
  await ensureWasm();

  let authHeader: string;
  try {
    const extraPeersJson = JSON.stringify(options.extraPeers ?? []);
    authHeader = wasmSignAdminRequest(token, action, payload, extraPeersJson);
  } catch (error) {
    throw toWasmClientError(error);
  }

  const headers: Record<string, string> = {
    "x-hogvaults-auth": authHeader,
  };

  let encodedBody: string | undefined;
  if (options.body !== undefined) {
    headers["Content-Type"] = "application/json";
    encodedBody = JSON.stringify(options.body);
  }

  const response = await fetch(path, {
    method: options.method ?? "GET",
    headers,
    body: encodedBody,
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
    const code = typeof parsed?.code === "string" ? parsed.code : "error";
    const message =
      typeof parsed?.error === "string"
        ? parsed.error
        : `Request failed (${response.status})`;
    throw new ApiClientError(response.status, code, message);
  }

  return parsed as T;
}

async function loadVaultSnapshot(
  token: string,
  extraPeers: string[],
  loader: (token: string, syncPeersJson: string) => Promise<string>,
): Promise<VaultData> {
  await ensureWasm();

  let sessionMemberId: string;
  try {
    sessionMemberId = JSON.parse(wasmMemberId(token)) as string;
  } catch (error) {
    throw toWasmClientError(error);
  }

  let persistentNodeIds: string[] = [];
  let nodesAuthError: ApiClientError | null = null;
  if (features.persistentNodes) {
    try {
      persistentNodeIds = await signedNodeRequest<string[]>(
        "/api/nodes",
        token,
        "list_nodes",
        "",
        { extraPeers },
      );
    } catch (error) {
      if (!(error instanceof ApiClientError && error.status === 401)) {
        throw error;
      }
      nodesAuthError = error;
    }
  }

  const syncPeers = uniqueRemotePeers([extraPeers, persistentNodeIds], sessionMemberId);
  let snapshot: Omit<VaultData, "persistent_node_ids">;
  try {
    const raw = await loader(token, JSON.stringify(syncPeers));
    snapshot = JSON.parse(raw) as Omit<VaultData, "persistent_node_ids">;
  } catch (error) {
    throw toWasmClientError(error);
  }

  if (snapshot.is_admin && nodesAuthError) {
    throw nodesAuthError;
  }

  return {
    ...snapshot,
    persistent_node_ids: persistentNodeIds,
  };
}

export async function startSessionVault(token: string, extraPeers: string[] = []): Promise<VaultData> {
  try {
    return await loadVaultSnapshot(token, extraPeers, wasmStartNode);
  } catch (error) {
    await stopSessionNode().catch(() => {});
    throw error;
  }
}

export function fetchVault(token: string, extraPeers: string[] = []): Promise<VaultData> {
  return loadVaultSnapshot(token, extraPeers, wasmFetchVault);
}

export async function readActiveVault(
  token: string,
  persistentNodeIds: string[],
): Promise<VaultData> {
  await ensureWasm();

  try {
    const raw = await wasmReadActiveVault(token);
    const snapshot = JSON.parse(raw) as Omit<VaultData, "persistent_node_ids">;
    return {
      ...snapshot,
      persistent_node_ids: persistentNodeIds,
    };
  } catch (error) {
    throw toWasmClientError(error);
  }
}

export async function stopSessionNode(): Promise<void> {
  await ensureWasm();
  await wasmStopNode();
}

export async function reconnectSessionNode(): Promise<boolean> {
  await ensureWasm();
  const raw = await wasmReconnectNode();
  return JSON.parse(raw) as boolean;
}

export async function publishChanges(
  token: string,
  expectedAdminsVersion: number,
  expectedVersion: number,
  queue: QueuedChange[],
  persistentNodeIds: string[],
  extraPeers: string[] = [],
): Promise<PublishResult> {
  await ensureWasm();

  const operations = queue.map((item) => {
    if (item.type === "set_label") return { type: item.type, id: item.id, label: item.label };
    if (item.type === "remove_label") return { type: item.type, id: item.id };
    if (item.type === "set") {
      return { type: "set", path: item.path, value: item.value };
    }
    if (item.type === "delete") {
      return { type: "delete", path: item.path };
    }
    return { type: item.type, path: item.path, id: item.id };
  });

  let sessionMemberId: string;
  try {
    sessionMemberId = JSON.parse(wasmMemberId(token)) as string;
  } catch (error) {
    throw toWasmClientError(error);
  }

  const syncPeers = uniqueRemotePeers([extraPeers, persistentNodeIds], sessionMemberId);

  try {
    const raw = await wasmPublishChanges(
      token,
      JSON.stringify(syncPeers),
      BigInt(expectedAdminsVersion),
      BigInt(expectedVersion),
      JSON.stringify(operations),
    );
    return JSON.parse(raw) as PublishResult;
  } catch (error) {
    throw toWasmClientError(error);
  }
}

export async function generateMember(
  token: string,
  options: GenerateMemberOptions,
  persistentNodeIds: string[],
): Promise<GeneratedMember> {
  await ensureWasm();

  let generated: { id: string; token: string };
  try {
    const raw = await wasmGenerateMember(
      token,
      options.peerWithAdmin,
      options.peerWithPersistentNodes,
      JSON.stringify(persistentNodeIds),
    );
    generated = JSON.parse(raw) as { id: string; token: string };
  } catch (error) {
    throw toWasmClientError(error);
  }

  return {
    id: generated.id,
    token: generated.token,
  };
}

export async function checkNodesStatus(
  token: string,
  nodeIds: string[],
): Promise<Record<string, boolean>> {
  await ensureWasm();

  try {
    const raw = await wasmCheckNodesStatus(token, JSON.stringify(nodeIds));
    return JSON.parse(raw) as Record<string, boolean>;
  } catch (error) {
    throw toWasmClientError(error);
  }
}

export async function createPersistentNode(
  token: string,
  nodeToken: string,
  expectedNodeId?: string,
  extraPeers: string[] = [],
): Promise<string[]> {
  await ensureWasm();

  let nodeId: string;
  try {
    nodeId = JSON.parse(wasmMemberId(nodeToken)) as string;
  } catch (error) {
    throw toWasmClientError(error);
  }

  if (expectedNodeId && nodeId !== expectedNodeId) {
    throw new ApiClientError(400, "bad_request", "The provided token does not match this member.");
  }

  const response = await signedNodeRequest<{ persistent_node_ids: string[] }>(
    "/api/nodes",
    token,
    "create_node",
    nodeId,
    {
      method: "POST",
      body: { token: nodeToken },
      extraPeers,
    },
  );

  return response.persistent_node_ids;
}

export function deletePersistentNode(
  token: string,
  nodeId: string,
  extraPeers: string[] = [],
): Promise<string[]> {
  return signedNodeRequest<string[]>(`/api/nodes/${nodeId}`, token, "delete_node", nodeId, {
    method: "DELETE",
    extraPeers,
  });
}

export function splitSecretPath(fullPath: string): { directoryPath: string; name: string } {
  const lastSlash = fullPath.lastIndexOf("/");
  if (lastSlash <= 0) {
    return { directoryPath: "/", name: fullPath.slice(1) };
  }
  return {
    directoryPath: fullPath.slice(0, lastSlash + 1),
    name: fullPath.slice(lastSlash + 1),
  };
}

export function isValidSegment(segment: string): boolean {
  if (!segment || segment === "." || segment === "..") {
    return false;
  }
  return /^[A-Za-z0-9._-]+$/.test(segment);
}

export function isValidSecretPath(path: string): boolean {
  if (!path.startsWith("/")) {
    return false;
  }
  return path.slice(1).split("/").every(isValidSegment);
}

export function isValidDirectoryPath(path: string): boolean {
  if (path === "/") {
    return true;
  }
  if (!path.startsWith("/") || !path.endsWith("/")) {
    return false;
  }
  return isValidSecretPath(path.slice(0, -1));
}

export function shortId(id: string): string {
  if (id.length <= 16) {
    return id;
  }
  return `${id.slice(0, 8)}…${id.slice(-8)}`;
}

export function formatTimestamp(seconds: number): string {
  return new Date(seconds * 1000).toLocaleString(undefined, {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

export function replayQueue(
  baseSecrets: Record<string, string>,
  baseMembers: Record<string, string[]>,
  baseLabels: Record<string, string>,
  queue: QueuedChange[],
): EffectiveVault {
  const labels = { ...baseLabels };
  const secrets: Record<string, string> = { ...baseSecrets };
  const secretStates: Record<string, SecretRowState> = {};

  for (const path of Object.keys(baseSecrets)) {
    secretStates[path] = "unchanged";
  }

  const memberSets = new Map<string, Set<string>>();
  const baseMemberKeys = new Set<string>();
  const memberStates: Record<string, MemberRowState> = {};

  for (const [path, ids] of Object.entries(baseMembers)) {
    memberSets.set(path, new Set(ids));
    for (const id of ids) {
      const key = `${path}::${id}`;
      baseMemberKeys.add(key);
      memberStates[key] = "unchanged";
    }
  }

  for (const item of queue) {
    if (item.type === "set_label") {
      labels[item.id] = item.label;
      continue;
    }
    if (item.type === "remove_label") {
      delete labels[item.id];
      continue;
    }

    if (item.type === "set") {
      const existedInBase = Object.prototype.hasOwnProperty.call(baseSecrets, item.path);
      secrets[item.path] = item.value;
      if (!existedInBase) {
        secretStates[item.path] = "added";
      } else {
        secretStates[item.path] = "modified";
      }
      continue;
    }

    if (item.type === "delete") {
      const existedInBase = Object.prototype.hasOwnProperty.call(baseSecrets, item.path);
      if (existedInBase) {
        secrets[item.path] = baseSecrets[item.path];
        secretStates[item.path] = "deleted";
      } else {
        delete secrets[item.path];
        delete secretStates[item.path];
      }
      continue;
    }

    if (item.type === "add_member") {
      const key = `${item.path}::${item.id}`;
      let set = memberSets.get(item.path);
      if (!set) {
        set = new Set<string>();
        memberSets.set(item.path, set);
      }
      set.add(item.id);
      if (baseMemberKeys.has(key)) {
        memberStates[key] = "unchanged";
      } else {
        memberStates[key] = "added";
      }
      continue;
    }

    if (item.type === "remove_member") {
      const key = `${item.path}::${item.id}`;
      if (baseMemberKeys.has(key)) {
        let set = memberSets.get(item.path);
        if (!set) {
          set = new Set<string>();
          memberSets.set(item.path, set);
        }
        set.add(item.id);
        memberStates[key] = "removed";
      } else {
        memberSets.get(item.path)?.delete(item.id);
        delete memberStates[key];
      }
    }
  }

  const members: Record<string, string[]> = {};
  for (const [path, set] of memberSets.entries()) {
    if (set.size > 0) {
      members[path] = Array.from(set).sort();
    }
  }

  return { secrets, secretStates, members, memberStates, labels };
}
