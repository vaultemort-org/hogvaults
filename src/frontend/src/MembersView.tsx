import { useState, type ReactNode } from "react";
import { shortId, type MemberRowState } from "./api";
import { positionRowTooltip } from "./rowTooltip";
import { TrashIcon } from "./TrashIcon";

type MembersViewProps = {
  sessionMemberId: string;
  savedLabels: Record<string, string>;
  members: Record<string, string[]>;
  memberStates: Record<string, MemberRowState>;
  labels: Record<string, string>;
  persistentNodeIds: string[];
  busy: boolean;
  onOpenGenerate: () => void;
  onOpenGrant: (prefillPath?: string) => void;
  onQueueRevoke: (path: string, id: string) => void;
  onQueueLabel: (id: string, label: string) => void;
  onRemoveNode: (id: string) => void;
  onCopy: (label: string, text: string) => void;
};

export function MembersView({
  sessionMemberId,
  savedLabels,
  members,
  memberStates,
  labels,
  persistentNodeIds,
  busy,
  onOpenGenerate,
  onOpenGrant,
  onQueueRevoke,
  onQueueLabel,
  onRemoveNode,
  onCopy,
}: MembersViewProps) {
  const [editingId, setEditingId] = useState<string | null>(null);
  const [labelDraft, setLabelDraft] = useState("");

  const paths = Object.keys(members).sort();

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
          className="icon-btn icon-danger"
          title={hasLabel ? undefined : "Remove Persistent Node"}
          aria-label={`Remove Persistent Node ${shortId(id)}`}
          disabled={busy || hasLabel}
          onClick={() => onRemoveNode(id)}
        >
          <TrashIcon />
        </button>
        {hasLabel && (
          <span role="tooltip" id={tooltipId} className="row-tooltip">
            Remove the label and publish the change before removing this node.
          </span>
        )}
      </span>
    );
  }

  function memberRow(id: string, key: string, state: MemberRowState, action: ReactNode) {
    const label = labels[id] ?? "";
    const isSession = id === sessionMemberId;
    const isEditing = editingId === key;
    const labelChanged = labels[id] !== savedLabels[id];
    const rowState = state === "unchanged" && labelChanged ? "modified" : state;

    return (
      <div key={key} className={`member-item state-${rowState}`}>
        <div className="member-info">
          <div className="member-title-row">
            <span className={label ? "member-label" : "member-label unnamed"}>
              {label || "Unlabeled node"}
            </span>
            {isSession && <span className="hint">(this session)</span>}
            {state !== "unchanged" && (
              <span
                className={`state-tag ${state === "added" ? "tag-added" : "tag-deleted"}`}
              >
                {state === "added" ? "GRANT" : "REVOKE"}
              </span>
            )}
          </div>
          <code className="member-id" title={id}>{shortId(id)}</code>
        </div>

        <div className="secret-actions">
          <button
            type="button"
            className="icon-btn"
            title="Copy Full Node ID"
            aria-label={`Copy ID ${shortId(id)}`}
            onClick={() => onCopy("Node ID", id)}
          >
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              <rect x="9" y="9" width="13" height="13" rx="2" ry="2" />
              <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
            </svg>
          </button>
          <button
            type="button"
            className="icon-btn"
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
          {action}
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
          <button type="button" onClick={() => onOpenGrant("/")}>
            Grant Access
          </button>
          <button type="button" className="primary" disabled={busy} onClick={onOpenGenerate}>
            Generate Member
          </button>
        </div>
      </div>

      {persistentNodeIds.length > 0 && (
        <div className="path-group">
          <div className="path-group-header">
            <div className="path-group-toggle static">
              <span className="path-group-name">Online Persistent nodes on this server</span>
            </div>
          </div>

          <div className="secret-table">
            {persistentNodeIds.map((id) => memberRow(
              id,
              id,
              "unchanged",
              removeNodeButton(id),
            ))}
          </div>
        </div>
      )}

      {paths.length === 0 ? (
        <div className="empty-card">
          <h2>No member grants yet</h2>
          <p className="muted">Grant a member read access to a path and everything under it.</p>
          <button type="button" className="primary" disabled={busy} onClick={onOpenGenerate}>
            Generate Member
          </button>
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
                  <button
                    type="button"
                    className="icon-btn"
                    title={`Grant Access to ${path}`}
                    aria-label={`Grant Access to ${path}`}
                    onClick={() => onOpenGrant(path)}
                  >
                    +
                  </button>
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
                        className="small-btn danger-outline"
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
