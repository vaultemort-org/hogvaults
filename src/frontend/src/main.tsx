import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import {
  MAX_METADATA_VALUE_BYTES,
  ApiClientError,
  checkNodesStatus,
  createPersistentNode,
  deletePersistentNode,
  errorMessage,
  extractMemberLabels,
  generateMember,
  isValidDirectoryPath,
  isValidSecretPath,
  isValidSegment,
  memberLabelKey,
  memberMetadataEntries,
  parseMetadataKey,
  parsePeerIds,
  publishChanges,
  readActiveVault,
  readersForPath,
  reconnectSessionNode,
  replayQueue,
  secretNoteKey,
  shortId,
  splitSecretPath,
  startSessionVault,
  utf8ByteLength,
  stopSessionNode,
  fetchVault,
  formatTimestamp,
  type EffectiveVault,
  type GeneratedMember,
  type NodeStatus,
  type QueuedChange,
  type QueuedChangeInput,
  type VaultData,
} from "./api";
import { features, type SavedConnection, type SavedConnections } from "./features";
import { GuidesView } from "./GuidesView";
import { MembersView } from "./MembersView";
import { QueueSidebar, celebrationDurationMs, describeChange } from "./QueueSidebar";
import { RotationModal } from "./RotationModal";
import {
  DEFAULT_ROTATION_PROVIDER,
  ROTATION_PROVIDERS,
  ROTATION_PROVIDER_LIST,
  extractSecretRotations,
  maintenanceCredentialPaths,
  manualRevokeCommand,
  parseRotationMetadata,
  sameRotationTarget,
  secretRotationKey,
  type RotationConfigDraft,
  type RotationMetadata,
  type RotationProvider,
} from "./rotation";
import { SecretsView } from "./SecretsView";
import "./styles.css";

type Tab = "secrets" | "members" | "guides";

type ModalKind =
  | "create-secret"
  | "edit-secret"
  | "rotate-secret"
  | "generate-member"
  | "grant-member"
  | "revoke-member"
  | "create-node"
  | "remove-node"
  | "approve"
  | null;
type Toast = { id: number; kind: "success" | "error"; message: string; createdAt: number; dismissing?: boolean };

const workspaceTabs: ReadonlyArray<[Tab, string]> = [
  ["secrets", "Secrets"],
  ["members", "Members"],
  ["guides", "Guides"],
];
const publicTabs: ReadonlyArray<[Tab, string]> = [["secrets", "Sign In"], ["guides", "Guides"]];

const MODAL_FADE_MS = 150;
const TOAST_DURATION_MS = 8000;
const TOAST_EXIT_MS = 220;
const NODE_STATUS_POLL_MS = 30000;
const RECONNECT_COOLDOWN_MS = 3000;
const NEWER_VERSION_POLL_MS = 10000;

const DEFAULT_SYNCING_MESSAGE = "Syncing with vault peers…\nThis can take a few seconds.";

const THEME_OVERRIDE_KEY = "hogvaults-theme-override";
const prefersDark = window.matchMedia("(prefers-color-scheme: dark)");

function systemTheme(): "light" | "dark" {
  if (prefersDark.matches) return "dark";
  return "light";
}

function initialTheme() {
  const saved = localStorage.getItem(THEME_OVERRIDE_KEY);
  if (saved === "light" || saved === "dark") return saved;
  return systemTheme();
}

function normalizeDirectoryPath(raw: string): string {
  let path = raw.trim();
  if (!path) {
    return "/";
  }
  if (!path.startsWith("/")) {
    path = `/${path}`;
  }
  if (!path.endsWith("/")) {
    path = `${path}/`;
  }
  return path;
}

function Modal({
  title,
  onClose,
  children,
  notifications,
  busy,
  closing,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  notifications: ReactNode;
  busy: boolean;
  closing: boolean;
}) {
  const dialogRef = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (dialog && !dialog.open) {
      dialog.showModal();
    }
  }, []);

  return (
    <dialog
      ref={dialogRef}
      className={closing ? "modal closing" : "modal"}
      inert={closing}
      closedby={busy ? "none" : "closerequest"}
      aria-labelledby="modal-title"
      onCancel={(event) => {
        event.preventDefault();
        if (!busy) {
          onClose();
        }
      }}
    >
      <div className="modal-header">
        <h2 id="modal-title">{title}</h2>
        <button
          type="button"
          className="icon-btn"
          aria-label="Close Dialog"
          disabled={busy}
          onClick={onClose}
        >
          ×
        </button>
      </div>
      {children}
      {notifications}
    </dialog>
  );
}

function TimedToast({ toast, onDismiss }: { toast: Toast; onDismiss: () => void }) {
  // Opening or closing a native dialog remounts the toast in a different layer.
  const [elapsed] = useState(() => performance.now() - toast.createdAt);

  return (
    <div className={`toast ${toast.kind}${toast.dismissing ? " closing" : ""}`}>
      <span>{toast.message}</span>
      <button type="button" className="icon-btn" aria-label="Dismiss Notification" onClick={onDismiss}>
        ×
      </button>
      <div
        className="toast-timer"
        style={{ animationDuration: `${TOAST_DURATION_MS}ms`, animationDelay: `-${elapsed}ms` }}
      />
    </div>
  );
}

function HogvaultsApp() {
  const { savedConnections } = features;
  const [theme, setTheme] = useState<"light" | "dark">(initialTheme);
  const [token, setToken] = useState("");
  const [tokenInput, setTokenInput] = useState("");
  const [showExtraPeers, setShowExtraPeers] = useState(false);
  const [extraPeersInput, setExtraPeersInput] = useState("");
  const [extraPeers, setExtraPeers] = useState<string[]>([]);
  const [savedConnectionNames, setSavedConnectionNames] = useState<string[]>([]);
  const [savedConnectionsOpen, setSavedConnectionsOpen] = useState(false);
  const [rememberConnection, setRememberConnection] = useState(false);
  const [connectionName, setConnectionName] = useState("");
  const [tab, setTab] = useState<Tab>("secrets");
  const [vault, setVault] = useState<VaultData | null>(null);
  const [isStale, setIsStale] = useState(false);
  const [newestPublishedVersion, setNewestPublishedVersion] = useState(0);
  const [queue, setQueue] = useState<QueuedChange[]>([]);
  const [search, setSearch] = useState("");
  const [busy, setBusy] = useState(false);
  const [syncingMessage, setSyncingMessage] = useState<string | null>(null);
  const [shownSyncingMessage, setShownSyncingMessage] = useState<string | null>(null);
  const [isPublishing, setIsPublishing] = useState(false);
  const [celebratingUids, setCelebratingUids] = useState<ReadonlySet<string>>(new Set());
  const [modal, setModal] = useState<ModalKind>(null);
  const [shownModal, setShownModal] = useState<ModalKind>(null);
  const [toasts, setToasts] = useState<Toast[]>([]);

  const [secretPath, setSecretPath] = useState("/");
  const [secretName, setSecretName] = useState("");
  const [secretValue, setSecretValue] = useState("");
  const [secretNote, setSecretNote] = useState("");
  const [secretValueVisible, setSecretValueVisible] = useState(true);
  const [editingSecretPath, setEditingSecretPath] = useState("");
  const [rotationEnabled, setRotationEnabled] = useState(false);
  const [rotationProvider, setRotationProvider] = useState<RotationProvider>(
    DEFAULT_ROTATION_PROVIDER.id,
  );
  const [rotationCredentialPath, setRotationCredentialPath] = useState(
    DEFAULT_ROTATION_PROVIDER.credentialPrefix,
  );
  const [rotationConfigDraft, setRotationConfigDraft] = useState<RotationConfigDraft>(
    DEFAULT_ROTATION_PROVIDER.defaultDraft(),
  );
  const [rotatingSecretPath, setRotatingSecretPath] = useState("");
  const [rotationModalLocked, setRotationModalLocked] = useState(false);

  const [genLabel, setGenLabel] = useState("");
  const [genPath, setGenPath] = useState("");
  const [genPeerWithAdmin, setGenPeerWithAdmin] = useState(false);
  const [genPeerWithNodes, setGenPeerWithNodes] = useState(false);
  const [generatedMember, setGeneratedMember] = useState<GeneratedMember | null>(null);
  const [memberTokens, setMemberTokens] = useState<Record<string, string>>({});
  const [nodeStatuses, setNodeStatuses] = useState<Record<string, NodeStatus>>({});
  const [checkingNodes, setCheckingNodes] = useState(false);

  const [nodeToCreate, setNodeToCreate] = useState("");
  const [nodeTokenInput, setNodeTokenInput] = useState("");
  const [nodeToRemove, setNodeToRemove] = useState("");
  const [grantPath, setGrantPath] = useState("/");
  const [grantMemberId, setGrantMemberId] = useState("");
  const [revokePath, setRevokePath] = useState("");
  const [revokeMemberId, setRevokeMemberId] = useState("");
  const [revokeMetadataKeys, setRevokeMetadataKeys] = useState<string[]>([]);

  const toastSeq = useRef(1);
  const changeSeq = useRef(1);
  const sessionSeq = useRef(1);
  const celebrateTimer = useRef<number | null>(null);
  const statusCheckSession = useRef(0);
  const probedNodeIdsRef = useRef<string[]>([]);
  const busyRef = useRef(false);
  const lastReconnectAt = useRef(0);
  const needsReconnectRef = useRef(false);

  const dismissToast = useCallback((id: number) => {
    setToasts((prev) => prev.map((item) => (item.id === id ? { ...item, dismissing: true } : item)));
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((item) => item.id !== id));
    }, TOAST_EXIT_MS);
  }, []);

  const pushToast = useCallback((kind: "success" | "error", message: string) => {
    const id = toastSeq.current++;
    const createdAt = performance.now();
    setToasts((prev) => [...prev, { id, kind, message, createdAt }]);
    window.setTimeout(() => {
      dismissToast(id);
    }, TOAST_DURATION_MS);
  }, [dismissToast]);

  useEffect(() => {
    if (modal) {
      setShownModal(modal);
      return;
    }

    const timer = window.setTimeout(() => setShownModal(null), MODAL_FADE_MS);
    return () => window.clearTimeout(timer);
  }, [modal]);

  const isSyncing = busy && celebratingUids.size === 0;

  useEffect(() => {
    if (isSyncing) {
      setShownSyncingMessage(syncingMessage ?? DEFAULT_SYNCING_MESSAGE);
      return;
    }

    const timer = window.setTimeout(() => setShownSyncingMessage(null), TOAST_EXIT_MS);
    return () => window.clearTimeout(timer);
  }, [isSyncing, syncingMessage]);

  useEffect(() => {
    function followSystemTheme() {
      localStorage.removeItem(THEME_OVERRIDE_KEY);
      setTheme(systemTheme());
    }

    prefersDark.addEventListener("change", followSystemTheme);
    return () => prefersDark.removeEventListener("change", followSystemTheme);
  }, []);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    if (theme === systemTheme()) {
      localStorage.removeItem(THEME_OVERRIDE_KEY);
    } else {
      localStorage.setItem(THEME_OVERRIDE_KEY, theme);
    }
  }, [theme]);

  useEffect(() => {
    if (!savedConnections) {
      return;
    }

    savedConnections.names().then(setSavedConnectionNames, (error) => {
      pushToast("error", errorMessage(error, "Failed to read saved connections."));
    });
  }, [pushToast]);

  useEffect(() => {
    if (!savedConnectionsOpen) {
      return;
    }

    function closeMenu(event: Event) {
      const target = event.target as HTMLElement | null;
      if (target?.closest(".saved-connections")) {
        return;
      }

      setSavedConnectionsOpen(false);
    }

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        setSavedConnectionsOpen(false);
      }
    }

    window.addEventListener("pointerdown", closeMenu);
    window.addEventListener("keydown", handleKeyDown);

    return () => {
      window.removeEventListener("pointerdown", closeMenu);
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, [savedConnectionsOpen]);

  const savedLabels = useMemo(() => {
    if (!vault) {
      return {};
    }

    return extractMemberLabels(vault.metadata);
  }, [vault]);

  const effective = useMemo<EffectiveVault>(() => {
    if (!vault) {
      return {
        metadata: {},
        labels: {},
        secretNotes: {},
        secrets: {},
        secretStates: {},
        members: {},
        memberStates: {},
      };
    }
    return replayQueue(vault.secrets, vault.members, vault.metadata, queue);
  }, [vault, queue]);

  const savedRotations = useMemo(() => {
    if (!vault) {
      return {};
    }

    return extractSecretRotations(vault.metadata);
  }, [vault]);

  const existingPaths = useMemo(() => {
    const set = new Set<string>(["/"]);
    for (const fullPath of Object.keys(effective.secrets)) {
      set.add(splitSecretPath(fullPath).directoryPath);
    }
    for (const path of Object.keys(effective.members)) {
      set.add(path);
    }
    return Array.from(set).sort();
  }, [effective, memberTokens]);

  const knownMemberIds = useMemo(() => {
    const set = new Set<string>([...Object.keys(effective.labels), ...Object.keys(memberTokens)]);
    for (const ids of Object.values(effective.members)) {
      for (const id of ids) {
        set.add(id);
      }
    }
    return Array.from(set).sort();
  }, [effective, memberTokens]);

  const probedNodeIds = useMemo(() => {
    if (!vault) {
      return [];
    }

    const ids = new Set<string>([...knownMemberIds, ...vault.persistent_node_ids]);
    ids.delete(vault.session_member_id);

    return Array.from(ids).sort();
  }, [vault, knownMemberIds]);

  probedNodeIdsRef.current = probedNodeIds;
  busyRef.current = busy;

  const checkNodeStatuses = useCallback(async (notifyOnError = false) => {
    const ids = probedNodeIdsRef.current;
    const activeSession = sessionSeq.current;
    if (!token || ids.length === 0 || statusCheckSession.current === activeSession) {
      return;
    }

    statusCheckSession.current = activeSession;
    setCheckingNodes(true);

    try {
      const results = await checkNodesStatus(token, ids);
      if (sessionSeq.current !== activeSession) {
        return;
      }

      const checkedAt = Math.floor(Date.now() / 1000);
      setNodeStatuses((prev) => {
        const next = { ...prev };
        for (const [id, online] of Object.entries(results)) {
          let state: NodeStatus["state"] = "offline";
          let lastOnlineAt = prev[id]?.lastOnlineAt ?? null;
          if (online) {
            state = "online";
            lastOnlineAt = checkedAt;
          }

          next[id] = { state, checkedAt, lastOnlineAt };
        }
        return next;
      });
    } catch (error) {
      if (notifyOnError && sessionSeq.current === activeSession) {
        pushToast("error", errorMessage(error, "Failed to check node status."));
      }
    } finally {
      if (statusCheckSession.current === activeSession) {
        statusCheckSession.current = 0;
        if (sessionSeq.current === activeSession) {
          setCheckingNodes(false);
        }
      }
    }
  }, [token, pushToast]);

  const vaultId = vault?.vault_id ?? "";

  useEffect(() => {
    if (!vaultId || tab !== "members") {
      return;
    }

    void checkNodeStatuses();

    const interval = window.setInterval(() => {
      if (!document.hidden) {
        void checkNodeStatuses();
      }
    }, NODE_STATUS_POLL_MS);

    return () => {
      window.clearInterval(interval);
    };
  }, [vaultId, tab, checkNodeStatuses]);

  const vaultVersion = vault?.version ?? 0;
  const hasNewerVersion = newestPublishedVersion > vaultVersion;

  let reloadLabel = "Reload Vault from Peers";
  if (hasNewerVersion) {
    reloadLabel = "Newer Vault Version Available. Reload Vault from Peers";
  }

  useEffect(() => {
    if (!vaultVersion || busy || rotationModalLocked) {
      return;
    }

    let cancelled = false;

    async function checkForNewerVersion() {
      if (document.hidden) {
        return;
      }

      const activeVault = await readActiveVault(token, []).catch(() => null);
      if (cancelled || !activeVault) {
        return;
      }

      if (activeVault.version <= Math.max(vaultVersion, newestPublishedVersion)) {
        return;
      }

      setNewestPublishedVersion(activeVault.version);
      pushToast(
        "success",
        `Newer vault version published: ${formatTimestamp(activeVault.version)}.\nReload the vault to see it.`,
      );
    }

    const interval = window.setInterval(() => void checkForNewerVersion(), NEWER_VERSION_POLL_MS);
    return () => {
      cancelled = true;
      window.clearInterval(interval);
    };
  }, [token, vaultVersion, newestPublishedVersion, busy, rotationModalLocked, pushToast]);

  useEffect(() => {
    if (!vaultId) {
      needsReconnectRef.current = false;
      return;
    }

    let retryTimer: number | null = null;

    function triggerReconnect() {
      if (!needsReconnectRef.current || document.hidden || busyRef.current) {
        return;
      }

      const now = Date.now();
      const remaining = RECONNECT_COOLDOWN_MS - (now - lastReconnectAt.current);
      if (remaining > 0) {
        if (retryTimer === null) {
          retryTimer = window.setTimeout(() => {
            retryTimer = null;
            triggerReconnect();
          }, remaining);
        }
        return;
      }

      const activeSession = sessionSeq.current;
      needsReconnectRef.current = false;
      lastReconnectAt.current = now;
      void reconnectSessionNode()
        .then(async (reconnected) => {
          if (sessionSeq.current !== activeSession) {
            return;
          }
          if (!reconnected && token) {
            await startSessionVault(token, extraPeers);
            if (sessionSeq.current !== activeSession) {
              void stopSessionNode().catch(() => {});
            }
          }
        })
        .catch(() => {
          if (sessionSeq.current === activeSession) {
            needsReconnectRef.current = true;
          }
        });
    }

    if (!busy && needsReconnectRef.current) {
      triggerReconnect();
    }

    function handleVisibilityChange() {
      if (document.hidden) {
        needsReconnectRef.current = true;
      } else {
        triggerReconnect();
      }
    }

    function handleOffline() {
      needsReconnectRef.current = true;
    }

    function handleOnline() {
      needsReconnectRef.current = true;
      triggerReconnect();
    }

    function handlePageHide() {
      needsReconnectRef.current = true;
      void stopSessionNode().catch(() => {});
    }

    function handlePageShow(event: PageTransitionEvent) {
      if (event.persisted) {
        needsReconnectRef.current = true;
        triggerReconnect();
      }
    }

    window.addEventListener("focus", triggerReconnect);
    window.addEventListener("offline", handleOffline);
    window.addEventListener("online", handleOnline);
    document.addEventListener("visibilitychange", handleVisibilityChange);
    window.addEventListener("pagehide", handlePageHide);
    window.addEventListener("pageshow", handlePageShow);
    return () => {
      if (retryTimer !== null) {
        window.clearTimeout(retryTimer);
        retryTimer = null;
      }
      window.removeEventListener("focus", triggerReconnect);
      window.removeEventListener("offline", handleOffline);
      window.removeEventListener("online", handleOnline);
      document.removeEventListener("visibilitychange", handleVisibilityChange);
      window.removeEventListener("pagehide", handlePageHide);
      window.removeEventListener("pageshow", handlePageShow);
    };
  }, [vaultId, token, extraPeers, busy]);

  async function handleLogin(event: FormEvent) {
    event.preventDefault();
    const trimmed = tokenInput.trim();
    if (!trimmed) {
      return;
    }

    let peerIds: string[] = [];
    if (showExtraPeers) {
      const parsed = parsePeerIds(extraPeersInput);
      if (parsed.hasInvalid) {
        pushToast("error", "Peer IDs must be 64-character hex node IDs.");
        return;
      }
      peerIds = parsed.peerIds;
    }

    const name = connectionName.trim();
    if (rememberConnection && !name) {
      pushToast("error", "Connection name is required.");
      return;
    }

    const opened = await openVault(trimmed, peerIds);
    if (!opened || !rememberConnection || !savedConnections) {
      return;
    }

    try {
      await savedConnections.save({ name, token: trimmed, peers: peerIds });
      setSavedConnectionNames(await savedConnections.names());
      setRememberConnection(false);
      setConnectionName("");
      pushToast("success", `Saved connection: ${name}.`);
    } catch (error) {
      pushToast("error", errorMessage(error, "Failed to save the connection."));
    }
  }

  async function handleOpenSavedConnection(store: SavedConnections, name: string) {
    setSavedConnectionsOpen(false);
    setBusy(true);
    let connection: SavedConnection;
    try {
      connection = await store.read(name);
    } catch (error) {
      pushToast("error", errorMessage(error, "Failed to read the saved connection."));
      setBusy(false);
      return;
    }

    await openVault(connection.token, connection.peers);
  }

  async function handleForgetSavedConnection(store: SavedConnections, name: string) {
    try {
      await store.forget(name);

      const remainingNames = await store.names();
      setSavedConnectionNames(remainingNames);
      if (remainingNames.length === 0) {
        setSavedConnectionsOpen(false);
      }

      pushToast("success", `Removed saved token: ${name}.`);
    } catch (error) {
      pushToast("error", errorMessage(error, "Failed to forget the connection."));
    }
  }

  async function openVault(sessionToken: string, peerIds: string[]): Promise<boolean> {
    setBusy(true);
    try {
      const loaded = await startSessionVault(sessionToken, peerIds);
      sessionSeq.current += 1;
      setToken(sessionToken);
      setTokenInput("");
      setExtraPeers(peerIds);
      setShowExtraPeers(false);
      setExtraPeersInput("");
      setVault(loaded);
      setIsStale(false);
      setNewestPublishedVersion(0);
      setQueue([]);
      setMemberTokens({});
      setNodeStatuses({});
      setCheckingNodes(false);
      pushToast("success", "Signed in to Hogvaults.");
      return true;
    } catch (error) {
      pushToast("error", errorMessage(error, "Sign in failed."));
      return false;
    } finally {
      setBusy(false);
    }
  }

  function handleLogout() {
    sessionSeq.current += 1;
    if (celebrateTimer.current !== null) {
      window.clearTimeout(celebrateTimer.current);
      celebrateTimer.current = null;
    }
    void stopSessionNode().catch(() => {});
    setToken("");
    setExtraPeers([]);
    setShowExtraPeers(false);
    setExtraPeersInput("");
    setVault(null);
    setIsStale(false);
    setNewestPublishedVersion(0);
    setQueue([]);
    setMemberTokens({});
    setNodeStatuses({});
    setCheckingNodes(false);
    setBusy(false);
    setSyncingMessage(null);
    setIsPublishing(false);
    setCelebratingUids(new Set());
    setSearch("");
    setTab("secrets");
    setModal(null);
  }

  async function handleReloadLatest() {
    if (!token) {
      return;
    }
    const activeSession = sessionSeq.current;
    setBusy(true);
    setSyncingMessage("Reloading vault from peers…\nYour online node will stop for a moment.");
    try {
      const loaded = await fetchVault(token, extraPeers);
      if (sessionSeq.current !== activeSession) {
        return;
      }
      setVault(loaded);
      setIsStale(false);
      pushToast("success", `Loaded version: ${formatTimestamp(loaded.version)}.`);
    } catch (error) {
      if (sessionSeq.current === activeSession) {
        pushToast("error", errorMessage(error, "Failed to reload vault."));
      }
    } finally {
      setBusy(false);
      setSyncingMessage(null);
    }
  }

  async function handleExportVault() {
    if (!vault) {
      return;
    }

    try {
      const saved = await features.saveFile(`vaultemort-${vault.version}.json`, vault.encrypted_vault);
      if (!saved) {
        return;
      }
    } catch (error) {
      pushToast("error", errorMessage(error, "Failed to export the vault."));
      return;
    }

    pushToast("success", `Exported encrypted vault: ${formatTimestamp(vault.version)}.`);
  }

  function enqueue(change: QueuedChangeInput) {
    const uid = `chg-${changeSeq.current++}`;
    setQueue((prev) => [...prev, { ...change, uid }]);
  }

  function handleRemoveQueued(uid: string) {
    setQueue((prev) => {
      const target = prev.find((item) => item.uid === uid);
      const remaining = prev.filter((item) => item.uid !== uid);
      if (!target || target.type !== "set") {
        return remaining;
      }

      const existsInVault = Boolean(vault && Object.prototype.hasOwnProperty.call(vault.secrets, target.path));
      const hasOtherSet = remaining.some((item) => item.type === "set" && item.path === target.path);
      if (existsInVault || hasOtherSet) {
        return remaining;
      }

      return remaining.filter((item) => {
        if (item.type !== "set_metadata" && item.type !== "remove_metadata") {
          return true;
        }

        const parsed = parseMetadataKey(item.key);
        return !(parsed.kind === "secret_field" && parsed.path === target.path);
      });
    });
  }

  function resetRotationFields(existing: RotationMetadata | null) {
    if (!existing) {
      setRotationEnabled(false);
      setRotationProvider(DEFAULT_ROTATION_PROVIDER.id);
      setRotationCredentialPath(DEFAULT_ROTATION_PROVIDER.credentialPrefix);
      setRotationConfigDraft(DEFAULT_ROTATION_PROVIDER.defaultDraft());
      return;
    }

    const provider = ROTATION_PROVIDERS[existing.provider];
    setRotationEnabled(true);
    setRotationProvider(existing.provider);
    setRotationCredentialPath(existing.credential_path);
    setRotationConfigDraft(provider.draftFromConfig(existing.config));
  }

  function handleRotationProviderChange(nextProvider: RotationProvider) {
    const prevDef = ROTATION_PROVIDERS[rotationProvider];
    const nextDef = ROTATION_PROVIDERS[nextProvider];
    setRotationProvider(nextProvider);

    let existing: RotationMetadata | null = null;
    if (editingSecretPath) {
      existing = parseRotationMetadata(effective.metadata[secretRotationKey(editingSecretPath)]);
    }
    if (existing && existing.provider === nextProvider) {
      setRotationConfigDraft(nextDef.draftFromConfig(existing.config));
    } else {
      setRotationConfigDraft(nextDef.defaultDraft());
    }

    if (!rotationCredentialPath.trim() || rotationCredentialPath === prevDef.credentialPrefix) {
      setRotationCredentialPath(nextDef.credentialPrefix);
    }
  }

  function handleOpenCreateSecret(prefillPath = "/") {
    setSecretPath(prefillPath);
    setSecretName("");
    setSecretValue("");
    setSecretNote("");
    setSecretValueVisible(true);
    setEditingSecretPath("");
    resetRotationFields(null);
    setModal("create-secret");
  }

  function handleOpenEditSecret(path: string) {
    setEditingSecretPath(path);
    setSecretValue(effective.secrets[path] ?? "");
    setSecretNote(effective.secretNotes[path] ?? "");
    setSecretValueVisible(false);
    const existing = parseRotationMetadata(effective.metadata[secretRotationKey(path)]);
    resetRotationFields(existing);
    setModal("edit-secret");
  }

  function handleOpenRotateSecret(path: string) {
    setRotatingSecretPath(path);
    setRotationModalLocked(false);
    setModal("rotate-secret");
  }

  function applyRotationTargetGuard(
    existing: RotationMetadata | null,
    next: RotationMetadata,
  ): RotationMetadata | null {
    if (!existing || sameRotationTarget(existing, next)) {
      return next;
    }

    if (existing.previous || existing.pending_revocations.length > 0) {
      pushToast(
        "error",
        "Revoke or dismiss tracked previous and unrevoked tokens in the Rotate modal before changing rotation provider or target.",
      );
      return null;
    }

    if (existing.current) {
      const command = manualRevokeCommand(existing, existing.current.external_id);
      pushToast(
        "success",
        `Target changed. Previous token ${existing.current.external_id} is no longer tracked — revoke manually if unused: ${command}`,
      );
    }

    return { ...next, current: null, previous: null, pending_revocations: [] };
  }

  function buildDraftRotation(existing: RotationMetadata | null): RotationMetadata | null {
    const credentialPath = rotationCredentialPath.trim();
    if (!isValidSecretPath(credentialPath)) {
      pushToast("error", "Maintenance credential path must be a valid secret path.");
      return null;
    }

    if (!credentialPath.startsWith("/_hogvaults/")) {
      pushToast("error", "Maintenance credentials must be stored under /_hogvaults/.");
      return null;
    }

    const provider = ROTATION_PROVIDERS[rotationProvider];
    const validated = provider.validateDraft(rotationConfigDraft);
    if (!validated.ok) {
      pushToast("error", validated.error);
      return null;
    }

    const next: RotationMetadata = {
      version: 1,
      provider: rotationProvider,
      credential_path: credentialPath,
      config: validated.config,
      current: existing?.current ?? null,
      previous: existing?.previous ?? null,
      pending_revocations: existing?.pending_revocations ?? [],
    };

    return applyRotationTargetGuard(existing, next);
  }

  function handleCreateSecretSubmit(event: FormEvent) {
    event.preventDefault();
    const directoryPath = normalizeDirectoryPath(secretPath);
    const name = secretName.trim();
    const fullPath = `${directoryPath}${name}`;

    if (!isValidDirectoryPath(directoryPath) || !isValidSegment(name) || !isValidSecretPath(fullPath)) {
      pushToast("error", "Path segments may only contain letters, digits, '.', '-', and '_'.");
      return;
    }

    if (Object.prototype.hasOwnProperty.call(effective.secrets, fullPath)) {
      pushToast("error", "Secret already exists. Edit it instead.");
      return;
    }

    const trimmedNote = secretNote.trim();
    if (trimmedNote && utf8ByteLength(trimmedNote) > MAX_METADATA_VALUE_BYTES) {
      pushToast("error", `Note must be at most ${MAX_METADATA_VALUE_BYTES} bytes.`);
      return;
    }

    let draftRotation: RotationMetadata | null = null;
    if (rotationEnabled) {
      draftRotation = buildDraftRotation(null);
      if (!draftRotation) {
        return;
      }
    }

    enqueue({
      type: "set",
      color: "add",
      path: fullPath,
      value: secretValue.replace(/[\r\n]/g, ""),
    });

    if (trimmedNote) {
      enqueue({
        type: "set_metadata",
        color: "add",
        key: secretNoteKey(fullPath),
        value: trimmedNote,
      });
    }

    if (draftRotation) {
      enqueue({
        type: "set_metadata",
        color: "add",
        key: secretRotationKey(fullPath),
        value: JSON.stringify(draftRotation),
      });
    }

    setModal(null);
  }

  function handleEditSecretSubmit(event: FormEvent) {
    event.preventDefault();
    const path = editingSecretPath;
    const nextNote = secretNote.trim();
    if (nextNote && utf8ByteLength(nextNote) > MAX_METADATA_VALUE_BYTES) {
      pushToast("error", `Note must be at most ${MAX_METADATA_VALUE_BYTES} bytes.`);
      return;
    }

    const rotationKey = secretRotationKey(path);
    const currentRotationRaw = effective.metadata[rotationKey];
    const existingRotation = parseRotationMetadata(currentRotationRaw);
    let draftRotation: RotationMetadata | null = null;
    if (rotationEnabled) {
      draftRotation = buildDraftRotation(existingRotation);
      if (!draftRotation) {
        return;
      }
    } else if (
      existingRotation &&
      (existingRotation.previous || existingRotation.pending_revocations.length > 0)
    ) {
      pushToast(
        "error",
        "Revoke or dismiss tracked previous and unrevoked tokens in the Rotate modal before disabling rotation.",
      );
      return;
    }

    const currentValue = effective.secrets[path] ?? "";
    if (secretValue !== currentValue) {
      const nextValue = secretValue.replace(/[\r\n]/g, "");
      if (nextValue !== currentValue) {
        const existsInVault = Boolean(vault && Object.prototype.hasOwnProperty.call(vault.secrets, path));
        let color: "add" | "update" = "add";
        if (existsInVault) {
          color = "update";
        }

        enqueue({
          type: "set",
          color,
          path,
          value: nextValue,
        });
      }
    }

    const currentNote = (effective.secretNotes[path] ?? "").trim();
    if (nextNote !== currentNote) {
      const noteKey = secretNoteKey(path);
      if (nextNote) {
        const existedInVault = Boolean(vault && Object.prototype.hasOwnProperty.call(vault.metadata, noteKey));
        let noteColor: "add" | "update" = "add";
        if (existedInVault) {
          noteColor = "update";
        }

        enqueue({ type: "set_metadata", color: noteColor, key: noteKey, value: nextNote });
      } else {
        enqueue({ type: "remove_metadata", color: "remove", key: noteKey });
      }
    }

    let nextRotationRaw = "";
    if (draftRotation) {
      nextRotationRaw = JSON.stringify(draftRotation);
    }

    if (nextRotationRaw !== (currentRotationRaw ?? "")) {
      if (nextRotationRaw) {
        const existedInVault = Boolean(
          vault && Object.prototype.hasOwnProperty.call(vault.metadata, rotationKey),
        );
        let rotationColor: "add" | "update" = "add";
        if (existedInVault) {
          rotationColor = "update";
        }

        enqueue({ type: "set_metadata", color: rotationColor, key: rotationKey, value: nextRotationRaw });
      } else {
        enqueue({ type: "remove_metadata", color: "remove", key: rotationKey });
      }
    }

    setModal(null);
  }

  function handleQueueSecretDelete(path: string) {
    const existingRotation = parseRotationMetadata(effective.metadata[secretRotationKey(path)]);
    if (
      existingRotation &&
      (existingRotation.previous || existingRotation.pending_revocations.length > 0)
    ) {
      pushToast(
        "error",
        "Revoke or dismiss tracked previous and unrevoked tokens in the Rotate modal before deleting this secret.",
      );
      return;
    }

    enqueue({
      type: "delete",
      color: "remove",
      path,
    });
  }

  function handleOpenGenerateMember() {
    setGenLabel("");
    setGenPath("");
    setGenPeerWithAdmin(false);
    setGenPeerWithNodes((vault?.persistent_node_ids.length ?? 0) > 0);
    setGeneratedMember(null);
    setModal("generate-member");
  }

  async function handleGenerateMemberSubmit(event: FormEvent) {
    event.preventDefault();
    if (busy || !token) {
      return;
    }

    const rawPath = genPath.trim();
    let path = "";
    if (rawPath) {
      path = normalizeDirectoryPath(rawPath);
    }

    if (path && !isValidDirectoryPath(path)) {
      pushToast("error", "Invalid path.");
      return;
    }

    const activeSession = sessionSeq.current;
    setBusy(true);
    try {
      const member = await generateMember(
        token,
        {
          peerWithAdmin: genPeerWithAdmin,
          peerWithPersistentNodes: genPeerWithNodes,
        },
        vault?.persistent_node_ids ?? [],
      );
      if (sessionSeq.current !== activeSession) {
        return;
      }
      setGeneratedMember(member);
      setMemberTokens((prev) => ({ ...prev, [member.id]: member.token }));
      if (path) {
        enqueue({
          type: "add_member",
          color: "add",
          path,
          id: member.id,
        });
      }
      pushToast("success", "Member token generated. Copy it before closing.");
      if (genLabel.trim()) {
        handleQueueLabel(member.id, genLabel.trim());
      }
    } catch (error) {
      if (sessionSeq.current === activeSession) {
        pushToast("error", errorMessage(error, "Failed to generate member."));
      }
    } finally {
      setBusy(false);
    }
  }

  function handleOpenGrantMember(prefillPath = "/", prefillMemberId = "") {
    setGrantPath(prefillPath);
    setGrantMemberId(prefillMemberId);
    setModal("grant-member");
  }

  function handleGrantMemberSubmit(event: FormEvent) {
    event.preventDefault();
    const path = normalizeDirectoryPath(grantPath);
    const id = grantMemberId.trim().toLowerCase();

    if (!isValidDirectoryPath(path)) {
      pushToast("error", "Invalid path.");
      return;
    }
    if (!/^[0-9a-f]{64}$/.test(id)) {
      pushToast("error", "Member ID must be a 64-character lowercase hex node ID.");
      return;
    }

    enqueue({
      type: "add_member",
      color: "add",
      path,
      id,
    });
    setModal(null);
  }

  function handleOpenRevokeMember(path: string, id: string) {
    setRevokePath(path);
    setRevokeMemberId(id);

    let otherGrants = 0;
    for (const [grantPath, ids] of Object.entries(effective.members)) {
      if (
        grantPath !== path
        && ids.includes(id)
        && effective.memberStates[`${grantPath}::${id}`] !== "removed"
      ) {
        otherGrants += 1;
      }
    }

    const isPersistent = Boolean(vault?.persistent_node_ids.includes(id));
    let initialMetadataKeys: string[] = [];
    if (otherGrants === 0 && !isPersistent) {
      initialMetadataKeys = memberMetadataEntries(effective.metadata, id).map((entry) => entry.key);
    }

    setRevokeMetadataKeys(initialMetadataKeys);
    setModal("revoke-member");
  }

  function handleRevokeMemberSubmit(event: FormEvent) {
    event.preventDefault();

    enqueue({
      type: "remove_member",
      color: "remove",
      path: revokePath,
      id: revokeMemberId,
    });

    for (const key of revokeMetadataKeys) {
      enqueue({
        type: "remove_metadata",
        color: "remove",
        key,
      });
    }

    setModal(null);
  }

  function handleQueueLabel(id: string, label: string) {
    if (label === (effective.labels[id] ?? "")) {
      return;
    }

    const key = memberLabelKey(id);
    if (label) {
      const existedInVault = Boolean(vault && Object.prototype.hasOwnProperty.call(vault.metadata, key));
      let color: "add" | "update" = "add";
      if (existedInVault) {
        color = "update";
      }

      enqueue({ type: "set_metadata", color, key, value: label });
    } else {
      enqueue({ type: "remove_metadata", color: "remove", key });
    }
  }

  async function handleCreateNode(event: FormEvent) {
    event.preventDefault();
    const trimmedToken = nodeTokenInput.trim();
    if (!token || busy || !trimmedToken) {
      return;
    }
    const activeSession = sessionSeq.current;
    setBusy(true);
    try {
      const persistentNodeIds = await createPersistentNode(
        token,
        trimmedToken,
        nodeToCreate || undefined,
        extraPeers,
      );
      if (sessionSeq.current !== activeSession) {
        return;
      }
      setVault((prev) => (prev ? { ...prev, persistent_node_ids: persistentNodeIds } : prev));
      setNodeTokenInput("");
      setModal(null);
      pushToast("success", "Persistent node started on this server.");
    } catch (error) {
      if (sessionSeq.current === activeSession) {
        let message = errorMessage(error, "Failed to start the persistent node.");
        if (error instanceof ApiClientError && error.status === 401) {
          message = "The provided token does not match this member.";
        }
        pushToast("error", message);
      }
    } finally {
      setBusy(false);
    }
  }

  async function handleRemoveNode(event: FormEvent) {
    event.preventDefault();
    if (!token || busy) {
      return;
    }
    const activeSession = sessionSeq.current;
    setBusy(true);
    try {
      const persistentNodeIds = await deletePersistentNode(token, nodeToRemove, extraPeers);
      if (sessionSeq.current !== activeSession) {
        return;
      }
      setVault((prev) => (prev ? { ...prev, persistent_node_ids: persistentNodeIds } : prev));
      setModal(null);
      pushToast("success", "Persistent node removed from this server.");
    } catch (error) {
      if (sessionSeq.current === activeSession) {
        pushToast("error", errorMessage(error, "Failed to remove the persistent node."));
      }
    } finally {
      setBusy(false);
    }
  }

  async function handleConfirmPublish() {
    if (busy || !token || !vault || queue.length === 0) {
      return;
    }

    const activeSession = sessionSeq.current;
    const publishedUids = new Set(queue.map((item) => item.uid));
    const changeCount = queue.length;
    setBusy(true);
    setSyncingMessage("Publishing changes…\nYour online node will stop for a moment.");
    setIsPublishing(true);
    let published;
    try {
      published = await publishChanges(
        token,
        vault.admins_version,
        vault.version,
        queue,
        vault.persistent_node_ids,
        extraPeers,
      );
    } catch (error) {
      if (sessionSeq.current !== activeSession) {
        return;
      }
      if (error instanceof ApiClientError && error.status === 409) {
        setModal(null);
        setIsStale(true);
        pushToast("error", error.message);
      } else {
        pushToast("error", errorMessage(error, "Publish failed."));
      }
      setBusy(false);
      setSyncingMessage(null);
      setIsPublishing(false);
      return;
    }

    if (sessionSeq.current !== activeSession) {
      return;
    }

    setIsPublishing(false);
    setSyncingMessage(null);
    const nextVault = await readActiveVault(token, vault.persistent_node_ids)
      .catch(() => fetchVault(token, extraPeers))
      .catch(() => null);
    if (sessionSeq.current !== activeSession) {
      return;
    }

    setModal(null);
    setCelebratingUids(publishedUids);

    celebrateTimer.current = window.setTimeout(() => {
      celebrateTimer.current = null;
      setQueue((prev) => prev.filter((item) => !publishedUids.has(item.uid)));
      setCelebratingUids(new Set());
      setBusy(false);
      if (nextVault) {
        setVault(nextVault);
        const changes = changeCount === 1 ? "1 change" : `${changeCount} changes`;
        pushToast("success", `Published version: ${formatTimestamp(published.version)}\n(${changes}).`);
      } else {
        setNewestPublishedVersion(published.version);
        pushToast(
          "error",
          `Published version: ${formatTimestamp(published.version)}, but reloading the vault failed. Click Reload Vault from Peers.`,
        );
      }
    }, celebrationDurationMs(changeCount));
  }

  function handleCopy(label: string, text: string) {
    void navigator.clipboard.writeText(text).then(
      () => pushToast("success", `Copied ${label} to clipboard`),
      () => pushToast("error", "Clipboard access denied."),
    );
  }

  const notifications = (
    <div className="toasts" aria-live="polite">
      {shownSyncingMessage && (
        <div className={isSyncing ? "toast syncing" : "toast syncing closing"}>
          <span className="sync-spinner" aria-hidden="true" />
          <span>{shownSyncingMessage}</span>
        </div>
      )}
      {toasts.map((toast) => (
        <TimedToast
          key={toast.id}
          toast={toast}
          onDismiss={() => dismissToast(toast.id)}
        />
      ))}
    </div>
  );

  const previewCreatePath = `${normalizeDirectoryPath(secretPath)}${secretName.trim()}`;
  let activeSecretPreviewPath = previewCreatePath;
  if (shownModal === "edit-secret") {
    activeSecretPreviewPath = editingSecretPath;
  }

  const secretPreviewReaders = readersForPath(activeSecretPreviewPath, effective.members, effective.memberStates);
  const secretPreviewHasNonAdmin = Boolean(
    vault && secretPreviewReaders.some((id) => !vault.admin_ids.includes(id)),
  );
  const isMaintenancePath = activeSecretPreviewPath.startsWith("/_hogvaults/");
  const revokeMemberMetadata = memberMetadataEntries(effective.metadata, revokeMemberId);
  const activeRotationProvider = ROTATION_PROVIDERS[rotationProvider];
  const RotationProviderFields = activeRotationProvider.ConfigFields;
  const suggestedCredentials = maintenanceCredentialPaths(effective.secrets, rotationProvider);
  let activeRotatingMetadata: RotationMetadata | null = null;
  if (rotatingSecretPath) {
    activeRotatingMetadata = savedRotations[rotatingSecretPath] ?? null;
  }
  let revokeOtherGrantCount = 0;
  for (const [grantPath, ids] of Object.entries(effective.members)) {
    if (
      grantPath !== revokePath
      && ids.includes(revokeMemberId)
      && effective.memberStates[`${grantPath}::${revokeMemberId}`] !== "removed"
    ) {
      revokeOtherGrantCount += 1;
    }
  }

  return (
    <div className="shell">
      <a className="skip-link" href="#main">Skip to content</a>

      <header className="topbar">
        <div className="topbar-left">
          <a
            className="brand"
            href="#/"
            onClick={(event) => {
              event.preventDefault();
              setTab("secrets");
            }}
          >
            <img src="/hogvaults-logo.png" alt="Hogvaults" />
          </a>

          {vault && (
            <span className="version-badge" tabIndex={0} aria-describedby="vault-version-date">
              <span className="version-badge-text">
                <span>Connected Vault</span>
                <span>Ver: {vault.version}</span>
              </span>
              <span className="version-popover" role="tooltip" id="vault-version-date">
                {formatTimestamp(vault.version)}
              </span>
            </span>
          )}

          <nav className="tabs" aria-label="Workspace">
            {(vault ? workspaceTabs : publicTabs).map(([id, label]) => (
              <button
                key={id}
                type="button"
                className={`tab-btn ${tab === id ? "active" : ""}`}
                aria-current={tab === id ? "page" : undefined}
                onClick={() => {
                  setTab(id);
                  setSavedConnectionsOpen(false);
                }}
              >
                {label}
              </button>
            ))}
          </nav>
        </div>

        <div className="topbar-right">
          {vault && (
            <button
              type="button"
              className="icon-btn"
              title="Export Encrypted Vault"
              aria-label="Export Encrypted Vault"
              disabled={busy}
              onClick={() => void handleExportVault()}
            >
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
                <polyline points="7 10 12 15 17 10" />
                <line x1="12" y1="15" x2="12" y2="3" />
              </svg>
            </button>
          )}

          {vault && (
            <button
              type="button"
              className={`icon-btn ${hasNewerVersion ? "has-update" : ""}`}
              title={reloadLabel}
              aria-label={reloadLabel}
              disabled={busy}
              onClick={() => void handleReloadLatest()}
            >
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <path d="M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" />
                <path d="M3 3v5h5" />
                <path d="M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16" />
                <path d="M16 16h5v5" />
              </svg>
            </button>
          )}

          <button
            type="button"
            className="theme-toggle"
            aria-label={theme === "dark" ? "Switch to Light Mode" : "Switch to Dark Mode"}
            title={theme === "dark" ? "Switch to Light Mode" : "Switch to Dark Mode"}
            onClick={() => setTheme(theme === "dark" ? "light" : "dark")}
          >
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              {theme === "dark" ? (
                <>
                  <circle cx="12" cy="12" r="4" />
                  <path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5" />
                </>
              ) : (
                <path d="M20.9 13A9 9 0 0 1 11 3.1 9 9 0 1 0 20.9 13Z" />
              )}
            </svg>
          </button>

          {vault && (
            <button type="button" disabled={busy} onClick={handleLogout}>
              Sign Out
            </button>
          )}
        </div>
      </header>

      {tab === "guides" ? <GuidesView /> : !vault ? (
        <main id="main" className="login">
          <h1>Sign in to Hogvaults.</h1>
          <p className="muted">
            Paste your <code>VAULTEMORT_TOKEN</code> to decrypt readable secrets, or manage and sign updates as an admin.
          </p>
          {savedConnections && savedConnectionNames.length > 0 && (
            <div className="saved-connections">
              <button
                type="button"
                className="saved-connections-trigger"
                aria-expanded={savedConnectionsOpen}
                disabled={busy}
                onClick={() => setSavedConnectionsOpen((open) => !open)}
              >
                <span>Pick saved tokens</span>
                <span className="chevron" aria-hidden="true">▾</span>
              </button>
              {savedConnectionsOpen && (
                <ul className="saved-connections-menu" aria-label="Saved tokens">
                  {savedConnectionNames.map((name) => (
                    <li key={name} className="saved-connection-item">
                      <button
                        type="button"
                        className="saved-connection-open"
                        title={name}
                        disabled={busy}
                        onClick={() => void handleOpenSavedConnection(savedConnections, name)}
                      >
                        {name}
                      </button>
                      <button
                        type="button"
                        className="saved-connection-remove"
                        title={`Remove ${name}`}
                        aria-label={`Remove ${name}`}
                        disabled={busy}
                        onClick={() => void handleForgetSavedConnection(savedConnections, name)}
                      >
                        ×
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          )}
          <form onSubmit={handleLogin}>
            <label>
              Vaultemort Token
              <input
                type="password"
                autoComplete="off"
                spellCheck={false}
                placeholder="<root_id>.<mesh_topic_id>.<secret_key>"
                required
                value={tokenInput}
                onChange={(event) => setTokenInput(event.target.value)}
              />
            </label>
            <label className="checkbox-row checkbox-muted">
              <input
                type="checkbox"
                checked={showExtraPeers}
                onChange={(event) => {
                  const checked = event.target.checked;
                  setShowExtraPeers(checked);
                  if (!checked) {
                    setExtraPeersInput("");
                  }
                }}
              />
              Additional Handshake Peers
            </label>
            {showExtraPeers && (
              <textarea
                rows={2}
                autoFocus
                autoComplete="off"
                spellCheck={false}
                aria-label="Additional Handshake Peers"
                placeholder="Peer node IDs (comma or newline separated)"
                value={extraPeersInput}
                onChange={(event) => setExtraPeersInput(event.target.value)}
              />
            )}
            {savedConnections && (
              <label className="checkbox-row checkbox-muted">
                <input
                  type="checkbox"
                  checked={rememberConnection}
                  onChange={(event) => setRememberConnection(event.target.checked)}
                />
                Remember Connection
              </label>
            )}
            {rememberConnection && (
              <input
                aria-label="Connection Name"
                placeholder="Connection name, e.g. Production"
                required
                spellCheck={false}
                value={connectionName}
                onChange={(event) => setConnectionName(event.target.value)}
              />
            )}
            <button type="submit" className="primary" disabled={busy}>
              {busy ? "Syncing with Peers…" : "Open Vault"}
            </button>
          </form>
          <p className="hint">
            Reloading signs you out.
          </p>
        </main>
      ) : (
        <main id="main" className={vault.is_admin ? "dashboard" : "dashboard read-only"}>
          <div key={tab} className="dashboard-main">
            {isStale && (
              <div className="stale-banner" role="alert">
                <div className="stale-banner-text">
                  <strong>Newer vault version available</strong>
                  <span>
                    Another admin updated the vault while you were editing (loaded {formatTimestamp(vault.version)}).
                    Publishing is paused until you reload. Your queued changes remain intact.
                  </span>
                </div>
                <div className="stale-banner-actions">
                  {queue.length > 0 && (
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => setQueue([])}
                    >
                      Clear Queue
                    </button>
                  )}
                  <button
                    type="button"
                    className="primary"
                    disabled={busy}
                    onClick={() => void handleReloadLatest()}
                  >
                    Reload Latest
                  </button>
                </div>
              </div>
            )}

            {tab === "secrets" && (
              <SecretsView
                isAdmin={vault.is_admin}
                secrets={effective.secrets}
                secretStates={effective.secretStates}
                notes={effective.secretNotes}
                rotations={savedRotations}
                members={vault.members}
                labels={savedLabels}
                search={search}
                onSearchChange={setSearch}
                onOpenCreate={handleOpenCreateSecret}
                onOpenEdit={handleOpenEditSecret}
                onQueueDelete={handleQueueSecretDelete}
                onOpenRotate={handleOpenRotateSecret}
                onCopy={handleCopy}
              />
            )}

            {tab === "members" && (
              <MembersView
                isAdmin={vault.is_admin}
                sessionMemberId={vault.session_member_id}
                rootId={vault.root_id}
                adminIds={vault.admin_ids}
                savedLabels={savedLabels}
                members={effective.members}
                memberStates={effective.memberStates}
                labels={effective.labels}
                persistentNodeIds={vault.persistent_node_ids}
                memberTokens={memberTokens}
                nodeStatuses={nodeStatuses}
                checkingNodes={checkingNodes}
                busy={busy}
                onCheckNodeStatuses={() => void checkNodeStatuses(true)}
                onOpenGenerate={handleOpenGenerateMember}
                onOpenGrant={handleOpenGrantMember}
                onOpenRevoke={handleOpenRevokeMember}
                onQueueLabel={handleQueueLabel}
                onCreateNode={(id) => {
                  setNodeToCreate(id);
                  let prefillToken = memberTokens[id] ?? "";
                  if (id === vault.session_member_id) {
                    prefillToken = token;
                  }
                  setNodeTokenInput(prefillToken);
                  setModal("create-node");
                }}
                onRemoveNode={(id) => {
                  setNodeToRemove(id);
                  setModal("remove-node");
                }}
                onCopy={handleCopy}
              />
            )}
          </div>

          {vault.is_admin && (
            <QueueSidebar
              queue={queue}
              labels={effective.labels}
              stale={isStale}
              busy={busy}
              publishing={isPublishing}
              celebratingUids={celebratingUids}
              onRemove={handleRemoveQueued}
              onClear={() => setQueue([])}
              onApprove={() => setModal("approve")}
            />
          )}
        </main>
      )}

      {vault?.is_admin && (shownModal === "create-secret" || shownModal === "edit-secret") && (
        <Modal
          notifications={notifications}
          title={shownModal === "create-secret" ? "New Secret" : "Edit Secret"}
          busy={busy}
          closing={modal === null}
          onClose={() => setModal(null)}
        >
          <form onSubmit={shownModal === "create-secret" ? handleCreateSecretSubmit : handleEditSecretSubmit}>
            {shownModal === "create-secret" ? (
              <>
                <label>
                  Path
                  <input
                    list="path-suggestions"
                    placeholder="/app/"
                    spellCheck={false}
                    value={secretPath}
                    onChange={(event) => setSecretPath(event.target.value)}
                  />
                  <datalist id="path-suggestions">
                    {existingPaths.map((path) => (
                      <option key={path} value={path} />
                    ))}
                  </datalist>
                </label>
                <label>
                  Secret name
                  <input
                    autoFocus
                    required
                    placeholder="DATABASE_URL"
                    spellCheck={false}
                    value={secretName}
                    onChange={(event) => setSecretName(event.target.value)}
                  />
                </label>
              </>
            ) : (
              <p className="hint">
                Path: <code>{editingSecretPath}</code>
              </p>
            )}
            <label>
              Value
              <div className="input-with-action">
                <input
                  type={secretValueVisible ? "text" : "password"}
                  autoFocus={shownModal === "edit-secret"}
                  required
                  autoComplete="off"
                  spellCheck={false}
                  placeholder="Single-line secret value"
                  value={secretValue}
                  onChange={(event) =>
                    setSecretValue(event.target.value.replace(/[\r\n]/g, ""))
                  }
                />
                <button
                  type="button"
                  className="icon-btn"
                  title={secretValueVisible ? "Hide Value" : "Reveal Value"}
                  aria-label={secretValueVisible ? "Hide Value" : "Reveal Value"}
                  onClick={() => setSecretValueVisible((visible) => !visible)}
                >
                  {secretValueVisible ? (
                    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                      <path d="M17.94 17.94A10.07 10.07 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94" />
                      <path d="M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.16 3.19" />
                      <line x1="1" y1="1" x2="23" y2="23" />
                    </svg>
                  ) : (
                    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                      <path d="M2 12s3-7 10-7 10 7 10 7-3 7-10 7-10-7-10-7Z" />
                      <circle cx="12" cy="12" r="3" />
                    </svg>
                  )}
                </button>
              </div>
            </label>
            <label>
              Note (admin-only, optional)
              <textarea
                rows={3}
                placeholder="Context, owner, or rotation notes…"
                value={secretNote}
                onChange={(event) => setSecretNote(event.target.value)}
              />
            </label>
            <label className="checkbox-row">
              <input
                type="checkbox"
                checked={rotationEnabled}
                onChange={(event) => setRotationEnabled(event.target.checked)}
              />
              Enable 3rd-party token rotation
            </label>
            {rotationEnabled && (
              <div className="rotation-config-box">
                <label>
                  Provider
                  <select
                    value={rotationProvider}
                    onChange={(event) =>
                      handleRotationProviderChange(event.target.value as RotationProvider)
                    }
                  >
                    {ROTATION_PROVIDER_LIST.map((provider) => (
                      <option key={provider.id} value={provider.id}>
                        {provider.optionLabel}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  Admin maintenance credential path
                  <input
                    list="rotation-credential-paths"
                    required
                    spellCheck={false}
                    placeholder={activeRotationProvider.credentialPlaceholder}
                    value={rotationCredentialPath}
                    onChange={(event) => setRotationCredentialPath(event.target.value)}
                  />
                  <datalist id="rotation-credential-paths">
                    {suggestedCredentials.map((credPath) => (
                      <option key={credPath} value={credPath} />
                    ))}
                  </datalist>
                </label>
                <RotationProviderFields
                  draft={rotationConfigDraft}
                  onChange={setRotationConfigDraft}
                />
              </div>
            )}
            {shownModal === "create-secret" && (
              <p className="hint">
                Full path: <code>{previewCreatePath}</code>
              </p>
            )}
            <div className="access-preview">
              <span className="access-preview-title">
                Who can read this, including queued changes ({secretPreviewReaders.length})
              </span>
              <div className="access-preview-list">
                {secretPreviewReaders.map((id) => {
                  const isReaderAdmin = vault.admin_ids.includes(id);
                  return (
                    <span
                      key={id}
                      className={`access-reader-pill ${isMaintenancePath && !isReaderAdmin ? "non-admin" : ""}`}
                      title={id}
                    >
                      {effective.labels[id] || shortId(id)}
                      {isReaderAdmin && " (admin)"}
                    </span>
                  );
                })}
              </div>
            </div>
            {isMaintenancePath && secretPreviewHasNonAdmin && (
              <div className="access-warning" role="alert">
                Non-admin members currently have read access to this <code>/_hogvaults/</code> path.
                Restrict root or parent path grants before storing admin maintenance credentials here.
              </div>
            )}
            <div className="modal-actions">
              <button type="button" disabled={busy} onClick={() => setModal(null)}>Cancel</button>
              <button type="submit" className="primary" disabled={busy}>
                {shownModal === "create-secret" ? "Queue Secret" : "Queue Changes"}
              </button>
            </div>
          </form>
        </Modal>
      )}

      {vault?.is_admin && shownModal === "rotate-secret" && activeRotatingMetadata && (
        <Modal
          notifications={notifications}
          title="Rotate Secret"
          busy={busy || rotationModalLocked}
          closing={modal === null}
          onClose={() => setModal(null)}
        >
          <RotationModal
            secretPath={rotatingSecretPath}
            rotation={activeRotatingMetadata}
            vault={vault}
            token={token}
            extraPeers={extraPeers}
            queueLength={queue.length}
            onLockCloseChange={setRotationModalLocked}
            onVaultUpdated={(nextVault) => {
              setVault(nextVault);
              setNewestPublishedVersion(nextVault.version);
            }}
            onCopy={handleCopy}
            onClose={() => setModal(null)}
            onNotify={pushToast}
          />
        </Modal>
      )}

      {vault?.is_admin && shownModal === "generate-member" && (
        <Modal notifications={notifications} title="Generate Member Token" busy={busy} closing={modal === null} onClose={() => setModal(null)}>
          {generatedMember ? (
            <div className="token-result">
              <label>
                <span className="label-row">
                  Node ID
                  <button
                    type="button"
                    className="small-btn icon-copy"
                    onClick={() => handleCopy("Node ID", generatedMember.id)}
                  >
                    Copy
                  </button>
                </span>
                <input readOnly value={generatedMember.id} />
              </label>
              <label>
                <span className="label-row">
                  VAULTEMORT_TOKEN (shown once)
                  <button
                    type="button"
                    className="small-btn icon-copy"
                    onClick={() => handleCopy("Member token", generatedMember.token)}
                  >
                    Copy
                  </button>
                </span>
                <textarea
                  readOnly
                  rows={3}
                  value={generatedMember.token}
                  onFocus={(event) => event.target.select()}
                />
              </label>
              <div className="modal-actions">
                <button type="button" className="primary" onClick={() => setModal(null)}>
                  Done
                </button>
              </div>
            </div>
          ) : (
            <form onSubmit={handleGenerateMemberSubmit}>
              <label>
                Label (queued on generation, optional)
                <input
                  autoFocus
                  maxLength={80}
                  placeholder="Production API worker"
                  value={genLabel}
                  onChange={(event) => setGenLabel(event.target.value)}
                />
              </label>
              <label>
                Grant access to a path (optional — queued on confirm)
                <input
                  list="path-suggestions-gen"
                  placeholder="Leave empty for no access"
                  spellCheck={false}
                  value={genPath}
                  onChange={(event) => setGenPath(event.target.value)}
                />
                <datalist id="path-suggestions-gen">
                  {existingPaths.map((path) => (
                    <option key={path} value={path} />
                  ))}
                </datalist>
              </label>
              <label className="checkbox-row">
                <input
                  type="checkbox"
                  checked={genPeerWithAdmin}
                  onChange={(event) => setGenPeerWithAdmin(event.target.checked)}
                />
                Add my node ID to the token peers
              </label>
              {vault && vault.persistent_node_ids.length > 0 && (
                <label className="checkbox-row">
                  <input
                    type="checkbox"
                    checked={genPeerWithNodes}
                    onChange={(event) => setGenPeerWithNodes(event.target.checked)}
                  />
                  Add this server's persistent nodes to the token peers
                </label>
              )}
              <div className="modal-actions">
                <button type="button" disabled={busy} onClick={() => setModal(null)}>Cancel</button>
                <button type="submit" className="primary" disabled={busy}>
                  {busy ? "Generating…" : "Generate Token"}
                </button>
              </div>
            </form>
          )}
        </Modal>
      )}

      {vault?.is_admin && shownModal === "grant-member" && (
        <Modal notifications={notifications} title="Grant Access" busy={busy} closing={modal === null} onClose={() => setModal(null)}>
          <form onSubmit={handleGrantMemberSubmit}>
            <label>
              Path
              <input
                list="path-suggestions-grant"
                required
                spellCheck={false}
                value={grantPath}
                onChange={(event) => setGrantPath(event.target.value)}
              />
              <datalist id="path-suggestions-grant">
                {existingPaths.map((path) => (
                  <option key={path} value={path} />
                ))}
              </datalist>
            </label>
            <label>
              Member Node ID
              <input
                autoFocus
                required
                spellCheck={false}
                placeholder="64-character hex node ID"
                value={grantMemberId}
                onChange={(event) => setGrantMemberId(event.target.value)}
              />
            </label>
            {knownMemberIds.length > 0 && (
              <div className="chip-picker">
                <span className="hint">Known nodes:</span>
                <div className="chip-list">
                  {knownMemberIds.map((id) => (
                    <button
                      key={id}
                      type="button"
                      className="small-btn"
                      onClick={() => setGrantMemberId(id)}
                    >
                      {effective.labels[id] ? `${effective.labels[id]} (${shortId(id)})` : shortId(id)}
                      {id === vault?.session_member_id && " (this session)"}
                    </button>
                  ))}
                </div>
              </div>
            )}
            <div className="modal-actions">
              <button type="button" disabled={busy} onClick={() => setModal(null)}>Cancel</button>
              <button type="submit" className="primary" disabled={busy}>Queue Grant</button>
            </div>
          </form>
        </Modal>
      )}

      {vault?.is_admin && shownModal === "revoke-member" && (
        <Modal notifications={notifications} title="Revoke Access" busy={busy} closing={modal === null} onClose={() => setModal(null)}>
          <form onSubmit={handleRevokeMemberSubmit}>
            <p>
              Revoke{" "}
              <strong>{effective.labels[revokeMemberId] || shortId(revokeMemberId)}</strong>{" "}
              (<code title={revokeMemberId}>{shortId(revokeMemberId)}</code>) from{" "}
              <code>{revokePath}</code>?
            </p>
            {revokeOtherGrantCount > 0 && (
              <p className="hint">
                This member still has access to {revokeOtherGrantCount} other{" "}
                {revokeOtherGrantCount === 1 ? "path" : "paths"}.
              </p>
            )}
            {vault.persistent_node_ids.includes(revokeMemberId) && (
              <p className="hint">
                This member is running as a persistent node on this server.
              </p>
            )}
            {revokeMemberMetadata.length > 0 && (
              <div className="metadata-checklist">
                <span className="hint">Also remove member metadata (optional):</span>
                {revokeMemberMetadata.map((entry) => {
                  const checked = revokeMetadataKeys.includes(entry.key);
                  return (
                    <label key={entry.key} className="checkbox-row">
                      <input
                        type="checkbox"
                        checked={checked}
                        onChange={(event) => {
                          if (event.target.checked) {
                            setRevokeMetadataKeys((prev) => [...prev, entry.key]);
                          } else {
                            setRevokeMetadataKeys((prev) => prev.filter((item) => item !== entry.key));
                          }
                        }}
                      />
                      <span className="metadata-check-text">
                        <code>{entry.field}</code>
                        <span className="metadata-check-value">{entry.value}</span>
                      </span>
                    </label>
                  );
                })}
              </div>
            )}
            <div className="modal-actions">
              <button type="button" disabled={busy} onClick={() => setModal(null)}>Cancel</button>
              <button type="submit" className="remove-node-btn" disabled={busy}>Queue Revoke</button>
            </div>
          </form>
        </Modal>
      )}

      {vault?.is_admin && shownModal === "create-node" && (
        <Modal notifications={notifications} title="Run Persistent Node?" busy={busy} closing={modal === null} onClose={() => setModal(null)}>
          <form onSubmit={handleCreateNode}>
            <p>
              {nodeToCreate ? (
                <>Start a persistent node on this server for <code title={nodeToCreate}>{shortId(nodeToCreate)}</code>. </>
              ) : (
                "Start a persistent node on this server using a member VAULTEMORT_TOKEN. "
              )}
              It will stay online and sync vault updates automatically.
            </p>
            {(nodeToCreate === vault.session_member_id || vault.admin_ids.includes(nodeToCreate)) && (
              <p className="hint">
                This stores an admin token on this server&apos;s persistent volume.
              </p>
            )}
            <label>
              Member VAULTEMORT_TOKEN
              <input
                type="password"
                autoFocus
                autoComplete="off"
                spellCheck={false}
                placeholder="<root_id>.<mesh_topic_id>.<secret_key>"
                required
                value={nodeTokenInput}
                onChange={(event) => setNodeTokenInput(event.target.value)}
              />
            </label>
            <div className="modal-actions">
              <button type="button" disabled={busy} onClick={() => setModal(null)}>Cancel</button>
              <button type="submit" className="primary" disabled={busy}>
                {busy ? "Starting…" : "Run Persistent Node"}
              </button>
            </div>
          </form>
        </Modal>
      )}

      {vault?.is_admin && shownModal === "remove-node" && (
        <Modal notifications={notifications} title="Remove Persistent Node?" busy={busy} closing={modal === null} onClose={() => setModal(null)}>
          <form onSubmit={handleRemoveNode}>
            <p>
              This stops <code title={nodeToRemove}>{shortId(nodeToRemove)}</code> and permanently deletes its token and vault copy from this server.
              Other nodes and access grants are unaffected.
            </p>
            <div className="modal-actions">
              <button type="button" autoFocus disabled={busy} onClick={() => setModal(null)}>Cancel</button>
              <button type="submit" className="remove-node-btn" disabled={busy}>
                {busy ? "Removing…" : "Remove Node"}
              </button>
            </div>
          </form>
        </Modal>
      )}

      {vault?.is_admin && shownModal === "approve" && (
        <Modal notifications={notifications} title="Confirm & Publish Changes" busy={busy} closing={modal === null} onClose={() => setModal(null)}>
          <p className="muted">
            Publish <strong>{queue.length}</strong> queued {queue.length === 1 ? "change" : "changes"} in order?
          </p>
          <ol className="confirm-list">
            {queue.map((item) => {
              const change = describeChange(item, effective.labels);
              return (
                <li key={item.uid} className={`confirm-item confirm-${item.color}`}>
                  <span className="confirm-badge">{change.badge}</span>
                  <code>{change.fullTitle}</code>
                </li>
              );
            })}
          </ol>
          <div className="modal-actions">
            <button type="button" disabled={busy} onClick={() => setModal(null)}>Cancel</button>
            <button
              type="button"
              className="primary"
              disabled={busy || isStale}
              onClick={() => void handleConfirmPublish()}
            >
              {isPublishing ? "Signing & Broadcasting…" : busy ? "Syncing…" : "Confirm & Publish"}
            </button>
          </div>
        </Modal>
      )}

      {!shownModal && notifications}

      <footer>
        <span>
          Made with ♥ by <a href="https://github.com/vaultemort-org" target="_blank" rel="noopener noreferrer">Vaultemort team</a>
          <br />
          Sponsored by <a href="https://infinition.jp/" target="_blank" rel="noopener noreferrer">Infinition</a>
        </span>
        <span>© 2026–now Hogvaults™</span>
      </footer>
    </div>
  );
}

createRoot(document.getElementById("root")!).render(<HogvaultsApp />);
