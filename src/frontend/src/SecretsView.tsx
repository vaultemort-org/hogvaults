import { useEffect, useMemo, useRef, useState } from "react";
import { shortId, splitSecretPath, type SecretRowState } from "./api";
import { positionRowTooltip } from "./rowTooltip";
import { TrashIcon } from "./TrashIcon";

type SecretsViewProps = {
  isAdmin: boolean;
  secrets: Record<string, string>;
  secretStates: Record<string, SecretRowState>;
  members: Record<string, string[]>;
  labels: Record<string, string>;
  search: string;
  onSearchChange: (value: string) => void;
  onOpenCreate: (prefillPath?: string) => void;
  onQueueEdit: (path: string, value: string) => void;
  onQueueDelete: (path: string) => void;
  onCopy: (label: string, text: string) => void;
};

type SecretEntry = {
  fullPath: string;
  name: string;
  value: string;
  state: SecretRowState;
};

export function SecretsView({
  isAdmin,
  secrets,
  secretStates,
  members,
  labels,
  search,
  onSearchChange,
  onOpenCreate,
  onQueueEdit,
  onQueueDelete,
  onCopy,
}: SecretsViewProps) {
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  const [revealed, setRevealed] = useState<Record<string, boolean>>({});
  const [edit, setEdit] = useState<{ path: string; value: string | null; visible: boolean } | null>(null);
  const searchInputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      const target = event.target as HTMLElement | null;
      const isInput =
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable);

      if (event.key === "/" && !isInput) {
        event.preventDefault();
        searchInputRef.current?.focus();
      }
    }

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, []);

  const groups = useMemo(() => {
    const query = search.trim().toLowerCase();
    const map = new Map<string, SecretEntry[]>();

    for (const fullPath of Object.keys(secrets).sort()) {
      const matches = !query || fullPath.toLowerCase().includes(query);
      if (!matches) {
        continue;
      }

      const { directoryPath, name } = splitSecretPath(fullPath);
      const entry: SecretEntry = {
        fullPath,
        name,
        value: secrets[fullPath],
        state: secretStates[fullPath] ?? "unchanged",
      };

      const existing = map.get(directoryPath);
      if (existing) {
        existing.push(entry);
      } else {
        map.set(directoryPath, [entry]);
      }
    }

    return Array.from(map.entries()).sort(([a], [b]) => a.localeCompare(b));
  }, [secrets, secretStates, search]);

  const readersByPath = useMemo(() => {
    const readers = new Map<string, string[]>();
    for (const [path] of groups) {
      const ids = new Set<string>();
      for (const [grant, nodes] of Object.entries(members)) {
        if (path.startsWith(grant)) {
          for (const id of nodes) ids.add(id);
        }
      }
      readers.set(path, Array.from(ids));
    }
    return readers;
  }, [groups, members]);

  const totalCount = Object.keys(secrets).length;

  function submitEdit() {
    if (!edit || edit.value === null) return;
    onQueueEdit(edit.path, edit.value);
    setEdit(null);
  }

  return (
    <section className="panel-stack" aria-label="Secrets">
      <div className="controls-bar">
        <div className="search-wrap">
          <svg className="search-icon" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <circle cx="11" cy="11" r="8" />
            <path d="m21 21-4.3-4.3" />
          </svg>
          <input
            ref={searchInputRef}
            className="search-input"
            aria-label="Search secrets"
            placeholder="Search secrets or paths…"
            value={search}
            onChange={(event) => onSearchChange(event.target.value)}
          />
          {search ? (
            <button
              type="button"
              className="search-clear"
              aria-label="Clear Search"
              onClick={() => onSearchChange("")}
            >
              ×
            </button>
          ) : (
            <kbd className="search-kbd" aria-hidden="true">/</kbd>
          )}
        </div>
        {isAdmin && (
          <button type="button" className="primary" onClick={() => onOpenCreate("/")}>
            New Secret
          </button>
        )}
      </div>

      {totalCount === 0 ? (
        <div className="empty-card">
          <h2>{isAdmin ? "No secrets yet" : "No readable secrets"}</h2>
          <p className="muted">
            {isAdmin
              ? "Add a secret to get started."
              : "This member does not have access to any secrets yet."}
          </p>
          {isAdmin && (
            <button type="button" className="primary" onClick={() => onOpenCreate("/")}>
              Create Secret
            </button>
          )}
        </div>
      ) : groups.length === 0 ? (
        <div className="empty-card">
          <h2>No matching secrets</h2>
          <p className="muted">Try a different path or key name.</p>
        </div>
      ) : (
        <div className="group-list">
          {groups.map(([path, entries]) => {
            const readers = readersByPath.get(path) ?? [];
            const isCollapsed = Boolean(collapsed[path]);
            const changedCount = entries.filter((entry) => entry.state !== "unchanged").length;

            return (
              <div className="path-group" key={path}>
                <div className="path-group-header">
                  <button
                    type="button"
                    className="path-group-toggle"
                    aria-expanded={!isCollapsed}
                    onClick={() =>
                      setCollapsed((prev) => ({ ...prev, [path]: !prev[path] }))
                    }
                  >
                    <span className={`chevron ${isCollapsed ? "collapsed" : ""}`} aria-hidden="true">▾</span>
                    <code className="path-group-name">{path}</code>
                    {changedCount > 0 && (
                      <span className="changed-pill">{changedCount} queued</span>
                    )}
                  </button>
                  {isAdmin && (
                    <button
                      type="button"
                      className="icon-btn"
                      title={`Add Secret in ${path}`}
                      aria-label={`Add Secret in ${path}`}
                      onClick={() => onOpenCreate(path)}
                    >
                      +
                    </button>
                  )}
                </div>

                {!isCollapsed && (
                  <div className="secret-table">
                    {entries.map((entry) => {
                      const draft = edit?.path === entry.fullPath ? edit : null;
                      const isRevealed = draft ? draft.visible : Boolean(revealed[entry.fullPath]);
                      const editFormId = `edit-${entry.fullPath}`;

                      return (
                        <div
                          key={entry.fullPath}
                          className={`secret-item state-${entry.state}`}
                        >
                          <div className="secret-key-col">
                            <code className="secret-name">{entry.name}</code>
                            <span className="secret-access" onMouseEnter={positionRowTooltip} onFocus={positionRowTooltip}>
                              <button
                                type="button"
                                className="access-count"
                                aria-label={`${readers.length} Nodes with Access to ${entry.fullPath}`}
                                aria-describedby={`access-${entry.fullPath}`}
                              >
                                <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                                  <path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" />
                                  <circle cx="9" cy="7" r="4" />
                                  <path d="M22 21v-2a4 4 0 0 0-3-3.87" />
                                  <path d="M16 3.13a4 4 0 0 1 0 7.75" />
                                </svg>
                                {readers.length}
                              </button>
                              <span className="row-tooltip" id={`access-${entry.fullPath}`} role="tooltip">
                                <strong>Current access</strong>
                                {readers.map((id) => (
                                  <span key={id} title={id}>
                                    {labels[id] && `${labels[id]} · `}<code>{shortId(id)}</code>
                                  </span>
                                ))}
                              </span>
                            </span>
                            {entry.state === "added" && (
                              <span className="state-tag tag-added">NEW</span>
                            )}
                            {entry.state === "modified" && (
                              <span className="state-tag tag-modified">MOD</span>
                            )}
                            {entry.state === "deleted" && (
                              <span className="state-tag tag-deleted">DEL</span>
                            )}
                          </div>

                          <div className="secret-value-col">
                            {draft ? (
                              <form
                                id={editFormId}
                                className="inline-edit-form"
                                onSubmit={(event) => {
                                  event.preventDefault();
                                  submitEdit();
                                }}
                              >
                                <input
                                  autoFocus
                                  type={isRevealed ? "text" : "password"}
                                  aria-label={`Edit Value for ${entry.fullPath}`}
                                  placeholder="Enter a replacement value"
                                  autoComplete="off"
                                  spellCheck={false}
                                  value={draft.value ?? ""}
                                  onChange={(event) =>
                                    setEdit({ ...draft, value: event.target.value.replace(/[\r\n]/g, "") })
                                  }
                                  onKeyDown={(event) => {
                                    if (event.key === "Escape") {
                                      setEdit(null);
                                    }
                                  }}
                                />
                              </form>
                            ) : isRevealed ? (
                              <code className="secret-plaintext">{entry.value}</code>
                            ) : (
                              <span className="secret-masked" aria-label="Hidden secret value">
                                ••••••••••••
                              </span>
                            )}
                          </div>

                          <div className="secret-actions">
                            {draft && (
                              <>
                                <button
                                  type="submit"
                                  form={editFormId}
                                  disabled={draft.value === null}
                                  className="icon-btn icon-confirm"
                                  title="Queue Change"
                                  aria-label={`Queue Change for ${entry.fullPath}`}
                                >
                                  <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                                    <path d="M20 6 9 17l-5-5" />
                                  </svg>
                                </button>
                                <button
                                  type="button"
                                  className="icon-btn"
                                  title="Cancel Editing"
                                  aria-label={`Cancel Editing ${entry.fullPath}`}
                                  onClick={() => setEdit(null)}
                                >
                                  <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                                    <path d="M18 6 6 18" />
                                    <path d="m6 6 12 12" />
                                  </svg>
                                </button>
                              </>
                            )}
                            <button
                              type="button"
                              className="icon-btn"
                              title={isRevealed ? "Hide Value" : "Reveal Value"}
                              aria-label={
                                isRevealed
                                  ? `Hide ${entry.fullPath}`
                                  : `Reveal ${entry.fullPath}`
                              }
                              onClick={() => {
                                if (draft) {
                                  if (draft.visible) {
                                    setRevealed((prev) => ({ ...prev, [entry.fullPath]: false }));
                                  }
                                  setEdit({ ...draft, visible: !draft.visible });
                                  return;
                                }
                                setRevealed((prev) => ({
                                  ...prev,
                                  [entry.fullPath]: !prev[entry.fullPath],
                                }));
                              }}
                            >
                              {isRevealed ? (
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
                            {!draft && (
                              <>
                                <button
                                  type="button"
                                  className="icon-btn icon-copy"
                                  title="Copy Value"
                                  aria-label={`Copy ${entry.fullPath}`}
                                  onClick={() => onCopy(entry.name, entry.value)}
                                >
                                  <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                                    <rect x="9" y="9" width="13" height="13" rx="2" ry="2" />
                                    <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
                                  </svg>
                                </button>
                                {isAdmin && (
                                  <button
                                    type="button"
                                    className="icon-btn icon-edit"
                                    title="Edit Value"
                                    aria-label={`Edit ${entry.fullPath}`}
                                    onClick={() => setEdit({ path: entry.fullPath, value: null, visible: true })}
                                  >
                                    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                                      <path d="M12 20h9" />
                                      <path d="M16.5 3.5a2.121 2.121 0 0 1 3 3L7 19l-4 1 1-4Z" />
                                    </svg>
                                  </button>
                                )}
                              </>
                            )}
                            {isAdmin && (
                              <button
                                type="button"
                                className="icon-btn icon-danger"
                                title="Queue Removal"
                                aria-label={`Delete ${entry.fullPath}`}
                                onClick={() => onQueueDelete(entry.fullPath)}
                              >
                                <TrashIcon />
                              </button>
                            )}
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}
