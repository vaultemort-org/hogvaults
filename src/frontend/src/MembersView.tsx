import { useEffect, useState, type ReactNode } from "react";
import { formatTimestamp, shortId, type MemberRowState, type NodeStatus } from "./api";
import { features } from "./features";
import { positionRowTooltip } from "./rowTooltip";

type MembersViewProps = {
  isAdmin: boolean;
  sessionMemberId: string;
  rootId: string;
  adminIds: string[];
  savedLabels: Record<string, string>;
  members: Record<string, string[]>;
  memberStates: Record<string, MemberRowState>;
  labels: Record<string, string>;
  persistentNodeIds: string[];
  memberTokens: Record<string, string>;
  nodeStatuses: Record<string, NodeStatus>;
  checkingNodes: boolean;
  busy: boolean;
  onCheckNodeStatuses: () => void;
  onOpenGenerate: () => void;
  onOpenGrant: (prefillPath?: string, prefillMemberId?: string) => void;
  onQueueRevoke: (path: string, id: string) => void;
  onQueueLabel: (id: string, label: string) => void;
  onCreateNode: (id: string) => void;
  onRemoveNode: (id: string) => void;
  onCopy: (label: string, text: string) => void;
};

export function MembersView({
  isAdmin,
  sessionMemberId,
  rootId,
  adminIds,
  savedLabels,
  members,
  memberStates,
  labels,
  persistentNodeIds,
  memberTokens,
  nodeStatuses,
  checkingNodes,
  busy,
  onCheckNodeStatuses,
  onOpenGenerate,
  onOpenGrant,
  onQueueRevoke,
  onQueueLabel,
  onCreateNode,
  onRemoveNode,
  onCopy,
}: MembersViewProps) {
  const [editingId, setEditingId] = useState<string | null>(null);
  const [labelDraft, setLabelDraft] = useState("");
  const [copyMenuKey, setCopyMenuKey] = useState<string | null>(null);

  useEffect(() => {
    if (!copyMenuKey) return;

    function closeMenu(event: Event) {
      const target = event.target as HTMLElement | null;
      if (target?.closest(".copy-dropdown")) return;
      setCopyMenuKey(null);
    }

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        setCopyMenuKey(null);
      }
    }

    window.addEventListener("pointerdown", closeMenu);
    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("pointerdown", closeMenu);
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, [copyMenuKey]);

  const paths = Object.keys(members).sort();
  const grantedIds = new Set<string>();
  for (const ids of Object.values(members)) {
    for (const id of ids) {
      grantedIds.add(id);
    }
  }

  const noAccessIds: string[] = [];
  for (const id of new Set([sessionMemberId, ...Object.keys(memberTokens), ...Object.keys(labels)])) {
    if (!grantedIds.has(id)) {
      noAccessIds.push(id);
    }
  }
  noAccessIds.sort();

  function queueLabel(id: string) {
    onQueueLabel(id, labelDraft.trim());
    setEditingId(null);
  }

  function removeNodeButton(id: string) {
    const hasLabel = Boolean(savedLabels[id] || labels[id]);
    const tooltipId = `remove-node-${id}`;

    return (
      <span
        className="node-removal"
        tabIndex={hasLabel ? 0 : undefined}
        aria-describedby={hasLabel ? tooltipId : undefined}
        onMouseEnter={positionRowTooltip}
        onFocus={positionRowTooltip}
      >
        <button
          type="button"
          className="small-btn danger-outline member-action-btn"
          title={hasLabel ? undefined : "Remove Persistent Node"}
          aria-label={`Remove Persistent Node ${shortId(id)}`}
          disabled={busy || hasLabel}
          onClick={() => onRemoveNode(id)}
        >
          Remove
        </button>
        {hasLabel && (
          <span role="tooltip" id={tooltipId} className="row-tooltip">
            Remove the label and publish the change before removing this node.
          </span>
        )}
      </span>
    );
  }

  function describeNodeStatus(
    id: string,
    isSession: boolean,
    isPersistent: boolean,
  ): { dotClass: string; label: string; tooltip: string } {
    if (isSession) {
      return { dotClass: "online", label: "Online", tooltip: "Online (this session)." };
    }

    const status = nodeStatuses[id];
    if (!status) {
      return { dotClass: "checking", label: "Checking node status", tooltip: "Checking node status…" };
    }

    const checked = formatTimestamp(status.checkedAt);
    if (status.state === "online") {
      return { dotClass: "online", label: "Online", tooltip: `Online — checked ${checked}.` };
    }

    let suffix = "";
    if (status.lastOnlineAt !== null) {
      suffix = ` Last seen ${formatTimestamp(status.lastOnlineAt)}.`;
    }

    if (isPersistent) {
      return {
        dotClass: "persistent-offline",
        label: "Unreachable",
        tooltip: `Unreachable — checked ${checked}.${suffix}`,
      };
    }

    return {
      dotClass: "offline",
      label: "Offline",
      tooltip: `Offline — checked ${checked}. Interval and relay-disabled nodes appear offline.${suffix}`,
    };
  }

  function nodeStatusBadge(id: string, key: string, isSession: boolean, isPersistent: boolean) {
    const { dotClass, label, tooltip } = describeNodeStatus(id, isSession, isPersistent);
    const tooltipId = `node-status-${key}`;

    return (
      <span
        className="node-status"
        role="img"
        tabIndex={0}
        aria-label={label}
        aria-describedby={tooltipId}
        onMouseEnter={positionRowTooltip}
        onFocus={positionRowTooltip}
      >
        <span className={`node-status-dot ${dotClass}`} aria-hidden="true" />
        <span role="tooltip" id={tooltipId} className="row-tooltip">
          {tooltip}
        </span>
      </span>
    );
  }

  function memberRow(id: string, key: string, state: MemberRowState, action: ReactNode) {
    const label = labels[id] ?? "";
    const isSession = id === sessionMemberId;
    const isEditing = editingId === key;
    const labelChanged = labels[id] !== savedLabels[id];
    const rowState = state === "unchanged" && labelChanged ? "modified" : state;
    const isPersistent = persistentNodeIds.includes(id);
    const isRoot = id === rootId;
    const isVaultAdmin = !isRoot && adminIds.includes(id);
    const canRunPersistentNode = features.persistentNodes && !isPersistent && (isSession || Boolean(memberTokens[id]));

    return (
      <div key={key} className={`member-item state-${rowState}`}>
        <div className="member-info">
          <div className="member-title-row">
            {nodeStatusBadge(id, key, isSession, isPersistent)}
            <span className={label ? "member-label" : "member-label unnamed"}>
              {label || "Unlabeled node"}
            </span>
            {isRoot && (
              <span
                className="role-badge role-root"
                tabIndex={0}
                aria-describedby={`role-root-${key}`}
                onMouseEnter={positionRowTooltip}
                onFocus={positionRowTooltip}
              >
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                  <path d="M11.562 3.266a.5.5 0 0 1 .876 0L15.39 8.87a1 1 0 0 0 1.516.294L21.183 5.5a.5.5 0 0 1 .798.519l-2.834 10.246a1 1 0 0 1-.956.734H5.81a1 1 0 0 1-.957-.734L2.02 6.02a.5.5 0 0 1 .798-.519l4.276 3.664a1 1 0 0 0 1.516-.294z" />
                  <path d="M5 21h14" />
                </svg>
                <span role="tooltip" id={`role-root-${key}`} className="row-tooltip">
                  Vault root node.
                </span>
              </span>
            )}
            {isVaultAdmin && (
              <span
                className="role-badge role-admin"
                tabIndex={0}
                aria-describedby={`role-admin-${key}`}
                onMouseEnter={positionRowTooltip}
                onFocus={positionRowTooltip}
              >
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                  <path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z" />
                </svg>
                <span role="tooltip" id={`role-admin-${key}`} className="row-tooltip">
                  Vault admin.
                </span>
              </span>
            )}
            {isPersistent && (
              <span
                className="persistent-node-badge"
                tabIndex={0}
                aria-describedby={`persistent-node-${key}`}
                onMouseEnter={positionRowTooltip}
                onFocus={positionRowTooltip}
              >
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                  <rect x="2" y="2" width="20" height="8" rx="2" ry="2" />
                  <rect x="2" y="14" width="20" height="8" rx="2" ry="2" />
                  <line x1="6" y1="6" x2="6.01" y2="6" />
                  <line x1="6" y1="18" x2="6.01" y2="18" />
                </svg>
                <span role="tooltip" id={`persistent-node-${key}`} className="row-tooltip">
                  Persisted node running on this server.
                </span>
              </span>
            )}
            {isSession && !isPersistent && (
              <span
                className="session-node-badge"
                tabIndex={0}
                aria-describedby={`session-node-${key}`}
                onMouseEnter={positionRowTooltip}
                onFocus={positionRowTooltip}
              >
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                  <rect x="2" y="2" width="20" height="8" rx="2" ry="2" />
                  <path d="M11 22H4a2 2 0 0 1-2-2v-4a2 2 0 0 1 2-2h6" />
                  <line x1="6" y1="6" x2="6.01" y2="6" />
                  <line x1="6" y1="18" x2="6.01" y2="18" />
                  <circle cx="17.5" cy="17.5" r="4.5" />
                  <polyline points="17.5 15.5 17.5 17.5 19 18.5" />
                </svg>
                <span role="tooltip" id={`session-node-${key}`} className="row-tooltip">
                  Temporary node running while this session is open.
                </span>
              </span>
            )}
            {isSession && <span className="hint">(this session)</span>}
            {state !== "unchanged" && (
              <span
                className={`state-tag ${state === "added" ? "tag-added" : "tag-deleted"}`}
              >
                {state === "added" ? "GRANT" : "REVOKE"}
              </span>
            )}
          </div>
          <span
            className="member-id-wrap"
            tabIndex={0}
            aria-describedby={`member-id-${key}`}
            onMouseEnter={positionRowTooltip}
            onFocus={positionRowTooltip}
          >
            <code className="member-id">{shortId(id)}</code>
            <span role="tooltip" id={`member-id-${key}`} className="row-tooltip">
              <code>{id}</code>
            </span>
          </span>
        </div>

        <div className="secret-actions">
          {memberTokens[id] ? (
            <div className="copy-dropdown">
              <button
                type="button"
                className="icon-btn icon-copy"
                title="Copy Node ID or Token"
                aria-label={`Copy ID or Token for ${shortId(id)}`}
                aria-expanded={copyMenuKey === key}
                aria-haspopup="menu"
                onClick={() => setCopyMenuKey((prev) => (prev === key ? null : key))}
              >
                <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                  <rect x="9" y="9" width="13" height="13" rx="2" ry="2" />
                  <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
                </svg>
              </button>
              {copyMenuKey === key && (
                <div className="copy-menu" role="menu">
                  <button
                    type="button"
                    role="menuitem"
                    onClick={() => {
                      setCopyMenuKey(null);
                      onCopy("Node ID", id);
                    }}
                  >
                    Copy Node ID
                  </button>
                  <button
                    type="button"
                    role="menuitem"
                    onClick={() => {
                      setCopyMenuKey(null);
                      onCopy("Member token", memberTokens[id]);
                    }}
                  >
                    Copy Member Token
                  </button>
                </div>
              )}
            </div>
          ) : (
            <button
              type="button"
              className="icon-btn icon-copy"
              title="Copy Full Node ID"
              aria-label={`Copy ID ${shortId(id)}`}
              onClick={() => onCopy("Node ID", id)}
            >
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <rect x="9" y="9" width="13" height="13" rx="2" ry="2" />
                <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
              </svg>
            </button>
          )}
          {isAdmin && (
            <button
              type="button"
              className="icon-btn icon-edit"
              title="Edit Label"
              aria-label={`Edit Label for ${shortId(id)}`}
              onClick={() => {
                setEditingId(key);
                setLabelDraft(label);
              }}
            >
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <path d="M12 20h9" />
                <path d="M16.5 3.5a2.121 2.121 0 0 1 3 3L7 19l-4 1 1-4Z" />
              </svg>
            </button>
          )}
          {isAdmin && action}
        </div>

        {isEditing && (
          <form
            className="inline-edit-form"
            onSubmit={(event) => {
              event.preventDefault();
              queueLabel(id);
            }}
          >
            <input
              autoFocus
              aria-label={`Label for ${shortId(id)}`}
              maxLength={80}
              placeholder="Label (e.g. Production API)"
              value={labelDraft}
              onChange={(event) => setLabelDraft(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Escape") {
                  setEditingId(null);
                }
              }}
            />
            <button
              type="submit"
              className="icon-btn icon-confirm"
              title="Queue Label"
              aria-label={`Queue Label for ${shortId(id)}`}
              disabled={busy}
            >
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <path d="M20 6 9 17l-5-5" />
              </svg>
            </button>
            <button
              type="button"
              className="icon-btn"
              title="Cancel Editing"
              aria-label={`Cancel Editing Label for ${shortId(id)}`}
              onClick={() => setEditingId(null)}
            >
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <path d="M18 6 6 18" />
                <path d="m6 6 12 12" />
              </svg>
            </button>
            {canRunPersistentNode && (
              <button
                type="button"
                className="small-btn run-node-btn"
                title="Run Persistent Node on This Server"
                disabled={busy}
                onClick={() => {
                  setEditingId(null);
                  onCreateNode(id);
                }}
              >
                Run Persistent Node
              </button>
            )}
          </form>
        )}
      </div>
    );
  }

  return (
    <section className="panel-stack" aria-label="Members">
      <div className="controls-bar">
        <h2>Member Access Grants</h2>
        <div className="actions">
          <button
            type="button"
            className="icon-btn"
            title="Check Node Status"
            aria-label="Check Node Status"
            disabled={checkingNodes}
            onClick={onCheckNodeStatuses}
          >
            <svg className={checkingNodes ? "spin" : undefined} width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              <path d="M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" />
              <path d="M3 3v5h5" />
              <path d="M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16" />
              <path d="M16 16h5v5" />
            </svg>
          </button>
          {isAdmin && (
            <>
              <button type="button" onClick={() => onOpenGrant("/")}>
                Grant Access
              </button>
              <button type="button" className="primary" disabled={busy} onClick={onOpenGenerate}>
                Generate Member
              </button>
            </>
          )}
        </div>
      </div>

      {isAdmin && features.persistentNodes && (
        <div className="path-group">
          <div className="path-group-header">
            <div className="path-group-toggle static">
              <span className="path-group-name">Online Persistent Nodes on This Server</span>
            </div>
            <button
              type="button"
              className="icon-btn"
              title="Run Persistent Node on This Server"
              aria-label="Run Persistent Node on This Server"
              disabled={busy}
              onClick={() => onCreateNode("")}
            >
              +
            </button>
          </div>

          {persistentNodeIds.length > 0 && (
            <div className="secret-table">
              {persistentNodeIds.map((id) => memberRow(
                id,
                id,
                "unchanged",
                removeNodeButton(id),
              ))}
            </div>
          )}
        </div>
      )}

      {noAccessIds.length > 0 && (
        <div className="path-group">
          <div className="path-group-header">
            <div className="path-group-toggle static">
              <span className="path-group-name">(no access)</span>
            </div>
            {isAdmin && (
              <button
                type="button"
                className="icon-btn"
                title="Generate Member Without Access"
                aria-label="Generate Member Without Access"
                disabled={busy}
                onClick={onOpenGenerate}
              >
                +
              </button>
            )}
          </div>

          <div className="secret-table">
            {noAccessIds.map((id) => memberRow(
              id,
              `no-access::${id}`,
              "unchanged",
              <button
                type="button"
                className="small-btn grant-outline member-action-btn"
                onClick={() => onOpenGrant("/", id)}
              >
                Grant
              </button>,
            ))}
          </div>
        </div>
      )}

      {paths.length === 0 ? (
        <div className="empty-card">
          <h2>No member grants yet</h2>
          <p className="muted">Grant a member read access to a path and everything under it.</p>
          {isAdmin && (
            <button type="button" className="primary" disabled={busy} onClick={onOpenGenerate}>
              Generate Member
            </button>
          )}
        </div>
      ) : (
        <div className="group-list">
          {paths.map((path) => {
            const ids = members[path];
            return (
              <div className="path-group" key={path}>
                <div className="path-group-header">
                  <div className="path-group-toggle static">
                    <code className="path-group-name">{path}</code>
                  </div>
                  {isAdmin && (
                    <button
                      type="button"
                      className="icon-btn"
                      title={`Grant Access to ${path}`}
                      aria-label={`Grant Access to ${path}`}
                      onClick={() => onOpenGrant(path)}
                    >
                      +
                    </button>
                  )}
                </div>

                <div className="secret-table">
                  {ids.map((id) => {
                    const stateKey = `${path}::${id}`;
                    const state = memberStates[stateKey] ?? "unchanged";
                    return memberRow(
                      id,
                      stateKey,
                      state,
                      <button
                        type="button"
                        className="small-btn danger-outline member-action-btn"
                        onClick={() => onQueueRevoke(path, id)}
                      >
                        Revoke
                      </button>,
                    );
                  })}
                </div>
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}
