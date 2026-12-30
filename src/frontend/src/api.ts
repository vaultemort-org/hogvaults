import initWasm, {
  fetch_vault as wasmFetchVault,
  check_nodes_status as wasmCheckNodesStatus,
  issue_provider_token as wasmIssueProviderToken,
  member_id as wasmMemberId,
  generate_member as wasmGenerateMember,
  publish_changes as wasmPublishChanges,
  read_active_vault as wasmReadActiveVault,
  reconnect_node as wasmReconnectNode,
  revoke_provider_token as wasmRevokeProviderToken,
  sign_admin_request as wasmSignAdminRequest,
  start_node as wasmStartNode,
  stop_node as wasmStopNode,
} from "./wasm/hogvaults_wasm";
import { features, type ExternalHttpRequest } from "./features";
import type {
  CreatedRotatedCredential,
  RotationCreateRequest,
  RotationRevokeRequest,
} from "./rotation";

export const MAX_METADATA_VALUE_BYTES = 16384;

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
  metadata: Record<string, string>;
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

export type MetadataEntry = {
  key: string;
  field: string;
  value: string;
};

export type ParsedMetadataKey =
  | { kind: "member_label"; id: string }
  | { kind: "member_field"; id: string; field: string }
  | { kind: "secret_field"; path: string; field: string }
  | { kind: "generic" };

export type QueuedChange = QueuedChangeInput & { uid: string };

export type QueuedChangeInput =
  | { type: "set"; color: "add" | "update"; path: string; value: string }
  | { type: "delete"; color: "remove"; path: string }
  | { type: "set_metadata"; color: "add" | "update"; key: string; value: string }
  | { type: "remove_metadata"; color: "remove"; key: string }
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
  metadata: Record<string, string>;
  labels: Record<string, string>;
  secretNotes: Record<string, string>;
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

export function memberLabelKey(id: string): string {
  return `member:${id}:label`;
}

export function secretNoteKey(path: string): string {
  return `secret:${path}:note`;
}

export function parseMetadataKey(key: string): ParsedMetadataKey {
  if (key.startsWith("member:")) {
    const remainder = key.slice("member:".length);
    const separator = remainder.indexOf(":");
    if (separator > 0) {
      const id = remainder.slice(0, separator);
      const field = remainder.slice(separator + 1);
      if (field === "label") {
        return { kind: "member_label", id };
      }

      if (field) {
        return { kind: "member_field", id, field };
      }
    }
  }

  if (key.startsWith("secret:")) {
    const remainder = key.slice("secret:".length);
    const separator = remainder.indexOf(":");
    if (separator > 0) {
      const path = remainder.slice(0, separator);
      const field = remainder.slice(separator + 1);
      if (field) {
        return { kind: "secret_field", path, field };
      }
    }
  }

  return { kind: "generic" };
}

export function extractMemberLabels(metadata: Record<string, string>): Record<string, string> {
  const labels: Record<string, string> = {};
  for (const [key, value] of Object.entries(metadata)) {
    const parsed = parseMetadataKey(key);
    if (parsed.kind === "member_label") {
      labels[parsed.id] = value;
    }
  }

  return labels;
}

export function extractSecretNotes(metadata: Record<string, string>): Record<string, string> {
  const notes: Record<string, string> = {};
  for (const [key, value] of Object.entries(metadata)) {
    const parsed = parseMetadataKey(key);
    if (parsed.kind === "secret_field" && parsed.field === "note") {
      notes[parsed.path] = value;
    }
  }

  return notes;
}

export function memberMetadataEntries(
  metadata: Record<string, string>,
  id: string,
): MetadataEntry[] {
  const entries: MetadataEntry[] = [];

  for (const key of Object.keys(metadata).sort()) {
    const parsed = parseMetadataKey(key);
    if (parsed.kind === "member_label" && parsed.id === id) {
      entries.push({ key, field: "label", value: metadata[key] });
      continue;
    }

    if (parsed.kind === "member_field" && parsed.id === id) {
      entries.push({ key, field: parsed.field, value: metadata[key] });
    }
  }

  return entries;
}

export function readersForPath(
  path: string,
  members: Record<string, string[]>,
  memberStates?: Record<string, MemberRowState>,
): string[] {
  const ids = new Set<string>();
  for (const [grant, nodes] of Object.entries(members)) {
    if (!path.startsWith(grant)) {
      continue;
    }

    for (const id of nodes) {
      if (memberStates?.[`${grant}::${id}`] === "removed") {
        continue;
      }

      ids.add(id);
    }
  }

  return Array.from(ids).sort();
}

export function utf8ByteLength(text: string): number {
  return new TextEncoder().encode(text).length;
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
    if (item.type === "set_metadata") {
      return { type: "set_metadata", key: item.key, value: item.value };
    }
    if (item.type === "remove_metadata") {
      return { type: "remove_metadata", key: item.key };
    }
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

function buildExternalHttpCallback(token: string, extraPeers: string[]) {
  const context = {
    signAdminRequest: async (action: string, payload: string) => {
      await ensureWasm();

      try {
        return wasmSignAdminRequest(token, action, payload, JSON.stringify(extraPeers));
      } catch (error) {
        throw toWasmClientError(error);
      }
    },
  };

  return async (requestJson: string): Promise<string> => {
    const request = JSON.parse(requestJson) as ExternalHttpRequest;
    const response = await features.externalHttp.send(request, context);
    return JSON.stringify(response);
  };
}

export async function issueProviderToken(
  token: string,
  request: RotationCreateRequest,
  extraPeers: string[] = [],
): Promise<CreatedRotatedCredential> {
  await ensureWasm();

  try {
    const sendHttp = buildExternalHttpCallback(token, extraPeers);
    const raw = await wasmIssueProviderToken(JSON.stringify(request), sendHttp);
    return JSON.parse(raw) as CreatedRotatedCredential;
  } catch (error) {
    throw toWasmClientError(error);
  }
}

export async function revokeProviderToken(
  token: string,
  request: RotationRevokeRequest,
  extraPeers: string[] = [],
): Promise<void> {
  await ensureWasm();

  try {
    const sendHttp = buildExternalHttpCallback(token, extraPeers);
    await wasmRevokeProviderToken(JSON.stringify(request), sendHttp);
  } catch (error) {
    throw toWasmClientError(error);
  }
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
  baseMetadata: Record<string, string>,
  queue: QueuedChange[],
): EffectiveVault {
  const metadata: Record<string, string> = { ...baseMetadata };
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
    if (item.type === "set_metadata") {
      metadata[item.key] = item.value;
      continue;
    }

    if (item.type === "remove_metadata") {
      delete metadata[item.key];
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
        for (const key of Object.keys(metadata)) {
          const parsed = parseMetadataKey(key);
          if (parsed.kind === "secret_field" && parsed.path === item.path) {
            delete metadata[key];
          }
        }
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

  const allMetadataKeys = new Set([...Object.keys(baseMetadata), ...Object.keys(metadata)]);
  for (const key of allMetadataKeys) {
    const parsed = parseMetadataKey(key);
    if (
      parsed.kind === "secret_field" &&
      secretStates[parsed.path] === "unchanged" &&
      baseMetadata[key] !== metadata[key]
    ) {
      secretStates[parsed.path] = "modified";
    }
  }

  const members: Record<string, string[]> = {};
  for (const [path, set] of memberSets.entries()) {
    if (set.size > 0) {
      members[path] = Array.from(set).sort();
    }
  }

  const labels = extractMemberLabels(metadata);
  const secretNotes = extractSecretNotes(metadata);

  return { metadata, labels, secretNotes, secrets, secretStates, members, memberStates };
}
