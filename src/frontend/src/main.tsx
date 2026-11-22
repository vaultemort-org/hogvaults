import { useEffect, useRef, useState, type FormEvent, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import {
  applicationPolicy,
  fieldsToValues,
  jsonRequest,
  parseSecretJson,
  validatePathSegment,
  vaultRequest,
  VaultError,
  type SecretField,
} from "./vault";
import "./styles.css";
import { FetchSecrets } from "./FetchSecrets";

const VAULT_LOOKUP_BATCH_SIZE = 8;
const USAGE_ACCESSORS_PER_REQUEST = 100;

type AppToken = {
  accessor: string;
  display_name: string;
  creation_time: number;
  expire_time: string | null;
  period?: number;
  policies: string[];
  meta?: { vaultemort_app?: string };
};

function belongsToApp(token: AppToken, app: string) {
  return token.meta?.vaultemort_app === app && token.policies.length === 1 &&
    token.policies[0] === `vaultemort-app-${app}`;
}

type UsageEvent = {
  time: string;
  operation: string;
  path: string;
  outcome: "success" | "denied" | "error";
};

type TokenUsage = {
  last_used: string | null;
  events: UsageEvent[];
  has_more: boolean;
};

type UsageResponse = {
  tokens: Record<string, TokenUsage>;
  scan_truncated: boolean;
  oldest_scanned_at: string | null;
  event_limit: number;
};

function Modal({ title, onClose, children, busy }: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  busy: boolean;
}) {
  const dialog = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    dialog.current?.showModal();
  }, []);

  return (
    <dialog ref={dialog} className="modal" aria-labelledby="modal-title"
      onCancel={(event) => {
        event.preventDefault();
        if (!busy) onClose();
      }}>
      <div className="toolbar">
        <h2 id="modal-title">{title}</h2>
        <button aria-label="Close dialog" disabled={busy} onClick={onClose}>×</button>
      </div>
      {children}
    </dialog>
  );
}

function Vaultemort() {
  const [showGuide, setShowGuide] = useState(window.location.hash === "#/fetch-secrets");
  const [session, setSession] = useState("");
  const [loginMethod, setLoginMethod] = useState("userpass");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [loginToken, setLoginToken] = useState("");
  const [sealStatus, setSealStatus] = useState("Checking Vault…");
  const [apps, setApps] = useState<string[]>([]);
  const [appNames, setAppNames] = useState<Record<string, string>>({});
  const [app, setApp] = useState("");
  const [fields, setFields] = useState<SecretField[]>([]);
  const [version, setVersion] = useState<number | null>(null);
  const [savedFields, setSavedFields] = useState<SecretField[]>([]);
  const [busy, setBusy] = useState(false);
  const [loading, setLoading] = useState(false);
  const [editorReady, setEditorReady] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [filter, setFilter] = useState("");
  const [newApp, setNewApp] = useState("");
  const [showValues, setShowValues] = useState(false);
  const [modal, setModal] = useState<"app" | "rename" | "token" | "history" | null>(null);
  const [tokenHours, setTokenHours] = useState("24");
  const [tokenName, setTokenName] = useState("");
  const [createdToken, setCreatedToken] = useState("");
  const [tokens, setTokens] = useState<AppToken[]>([]);
  const [tokensLoading, setTokensLoading] = useState(false);
  const [tokensError, setTokensError] = useState("");
  const [usage, setUsage] = useState<Record<string, TokenUsage>>({});
  const [usageLoading, setUsageLoading] = useState(false);
  const [usageError, setUsageError] = useState("");
  const [usageTruncated, setUsageTruncated] = useState(false);
  const [historyToken, setHistoryToken] = useState<AppToken | null>(null);
  const tokenRequest = useRef(0);

  const appLabel = appNames[app] || app;
  const dirty = JSON.stringify(fields) !== JSON.stringify(savedFields);

  useEffect(() => {
    function navigate() {
      if (window.location.hash === "#main") return;
      setShowGuide(window.location.hash === "#/fetch-secrets");
    }
    window.addEventListener("hashchange", navigate);
    return () => window.removeEventListener("hashchange", navigate);
  }, []);

  useEffect(() => {
    if (!notice) return;
    const timeout = window.setTimeout(() => setNotice(""), 6000);
    return () => window.clearTimeout(timeout);
  }, [notice]);

  useEffect(() => {
    document.cookie = "vaultemort_session=; Path=/; Max-Age=0; SameSite=Strict";
  }, []);

  useEffect(() => {
    vaultRequest("status")
      .then((status) => {
        if (!status.initialized) setSealStatus("Private Vault initialization required.");
        else if (status.sealed) setSealStatus("Vault is sealed. Unseal through the private operator connection.");
        else setSealStatus("Vault is unsealed");
      })
      .catch(() => setSealStatus("Vault is unavailable"));
  }, [session]);

  useEffect(() => {
    if (!session || !app) return;
    const controller = new AbortController();
    setLoading(true);
    setEditorReady(false);
    setFields([]);
    setVersion(null);
    setError("");
    setShowValues(false);
    setSavedFields([]);

    async function loadSecrets() {
      try {
        const secret = await vaultRequest(`secrets/${app}`, session, {
          signal: controller.signal,
        });
        const loadedFields = parseSecretJson(JSON.stringify(secret.data.data));
        setFields(loadedFields);
        setSavedFields(loadedFields);
        setVersion(secret.data.metadata.version);
        setEditorReady(true);
      } catch (cause) {
        if (controller.signal.aborted) return;
        setError(String(cause));
      } finally {
        if (!controller.signal.aborted) setLoading(false);
      }
    }

    void loadSecrets();
    void refreshTokens(app, session);

    return () => {
      controller.abort();
      tokenRequest.current += 1;
    };
  }, [session, app]);

  async function refreshApps(token: string) {
    try {
      const response = await vaultRequest("apps", token);
      const paths: string[] = response.data.keys.filter((key: string) => !key.endsWith("/"));
      const pathNamePairs: [string, string][] = [];

      for (let offset = 0; offset < paths.length; offset += VAULT_LOOKUP_BATCH_SIZE) {
        const batch = paths.slice(offset, offset + VAULT_LOOKUP_BATCH_SIZE);
        const batchPairs = await Promise.all(batch.map(async (path) => {
          const metadata = await vaultRequest(`metadata/${path}`, token);
          const customName = metadata.data.custom_metadata?.vaultemort_name;
          let name = path;
          if (typeof customName === "string" && customName) name = customName;
          return [path, name] as [string, string];
        }));
        pathNamePairs.push(...batchPairs);
      }

      const namesByPath = Object.fromEntries(pathNamePairs);
      setAppNames(namesByPath);
      setApps(paths.sort((first, second) => namesByPath[first].localeCompare(namesByPath[second])));
    } catch (cause) {
      if (cause instanceof VaultError && cause.status === 404) {
        setApps([]);
        setAppNames({});
      } else {
        throw cause;
      }
    }
  }

  async function refreshTokens(selectedApp: string, token: string) {
    const requestId = ++tokenRequest.current;
    setTokensLoading(true);
    setTokensError("");
    setTokens([]);
    setUsage({});
    setUsageError("");
    setUsageLoading(true);
    setUsageTruncated(false);

    try {
      const response = await vaultRequest("tokens", token);
      const accessors: string[] = response.data.keys;
      const appTokens: AppToken[] = [];

      for (let offset = 0; offset < accessors.length; offset += VAULT_LOOKUP_BATCH_SIZE) {
        if (requestId !== tokenRequest.current) return;
        const batch = accessors.slice(offset, offset + VAULT_LOOKUP_BATCH_SIZE);
        const batchTokens = await Promise.all(batch.map(async (accessor) => {
          try {
            const lookup = await vaultRequest("lookup-token", token, {
              method: "POST",
              body: JSON.stringify({ accessor }),
            });
            const details: AppToken = { ...lookup.data, accessor };
            if (belongsToApp(details, selectedApp)) return details;
          } catch (cause) {
            // A token can expire between listing its accessor and looking it up.
            if (!(cause instanceof VaultError && [400, 404].includes(cause.status))) throw cause;
          }
          return null;
        }));
        for (const details of batchTokens) {
          if (details) appTokens.push(details);
        }
      }

      if (requestId !== tokenRequest.current) return;
      setTokens(appTokens.sort((first, second) => second.creation_time - first.creation_time));
      setTokensLoading(false);

      try {
        const usageByAccessor: Record<string, TokenUsage> = {};
        let truncated = false;

        for (let offset = 0; offset < appTokens.length; offset += USAGE_ACCESSORS_PER_REQUEST) {
          if (requestId !== tokenRequest.current) return;
          const batch = appTokens.slice(offset, offset + USAGE_ACCESSORS_PER_REQUEST);
          const response: UsageResponse = await jsonRequest("/api/token-usage", token, {
            method: "POST",
            body: JSON.stringify({ accessors: batch.map((entry) => entry.accessor) }),
          });
          Object.assign(usageByAccessor, response.tokens);
          truncated ||= response.scan_truncated;
        }

        if (requestId === tokenRequest.current) {
          setUsage(usageByAccessor);
          setUsageTruncated(truncated);
        }
      } catch (cause) {
        if (requestId === tokenRequest.current) setUsageError(String(cause));
      }
    } catch (cause) {
      if (requestId === tokenRequest.current) setTokensError(String(cause));
    } finally {
      if (requestId === tokenRequest.current) {
        setTokensLoading(false);
        setUsageLoading(false);
      }
    }
  }

  async function login(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError("");

    try {
      let token = loginToken;
      if (loginMethod === "userpass") {
        const response = await vaultRequest(`login/${encodeURIComponent(username).replace(/%40/g, "@")}`, "", {
          method: "POST",
          body: JSON.stringify({ password }),
        });
        token = response.auth.client_token;
      } else {
        const response = await vaultRequest("session", token);
        if (response.data.policies.includes("root")) throw new Error("Use a dashboard administrator token, not root.");
      }

      setPassword("");
      setLoginToken("");
      setSession(token);
      await refreshApps(token);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function logout() {
    if (dirty && !window.confirm("Discard unsaved edits and sign out?")) return;
    setBusy(true);
    try {
      await vaultRequest("session", session, { method: "DELETE" });
    } catch {
      setNotice("Signed out locally. Vault could not confirm token revocation.");
    } finally {
      setSession("");
      setApp("");
      setFields([]);
      setApps([]);
      setAppNames({});
      setTokens([]);
      closeModal();
      setSavedFields([]);
      setError("");
      setBusy(false);
    }
  }

  function closeModal() {
    setModal(null);
    setCreatedToken("");
    setTokenName("");
    setHistoryToken(null);
    setNewApp("");
  }

  function openApp(selectedApp: string) {
    if (dirty && !window.confirm("Discard unsaved edits?")) return;
    setApp(selectedApp);
    setFields([]);
    setSavedFields([]);
    setEditorReady(false);
  }

  async function createApp(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError("");
    try {
      const name = validatePathSegment(newApp.trim());
      if (apps.some((path) => (appNames[path] || path) === name)) {
        throw new Error("An app with this name already exists.");
      }

      const id = crypto.randomUUID();
      await vaultRequest(`secrets/${id}`, session, {
        method: "POST",
        body: JSON.stringify({ data: {}, options: { cas: 0 } }),
      });
      await vaultRequest(`metadata/${id}`, session, {
        method: "POST",
        body: JSON.stringify({ custom_metadata: { vaultemort_name: name } }),
      });
      closeModal();
      setApp(id);
      setNotice(`Created ${name}.`);
      await refreshApps(session);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function saveSecrets() {
    if (!dirty || !editorReady || busy) return;
    if (!window.confirm(`Save changes to ${appLabel}? This replaces its current set of secrets.`)) return;
    setBusy(true);
    setError("");
    try {
      const response = await vaultRequest(`secrets/${app}`, session, {
        method: "POST",
        body: JSON.stringify({ data: fieldsToValues(fields) }),
      });
      setVersion(response.data.version);
      setSavedFields(fields);
      setNotice(`Saved ${appLabel}.`);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function deleteApp() {
    if (!window.confirm(`Permanently delete ${appLabel}, including ALL version history?`)) return;
    setBusy(true);
    setError("");
    try {
      await vaultRequest(`app-policy/${app}`, session, {
        method: "PUT", body: JSON.stringify({ policy: `path "apps/data/${app}" { capabilities = ["deny"] }` }),
      });
      const listed = await vaultRequest("tokens", session);
      for (const accessor of listed.data.keys) {
        try {
          const lookup = await vaultRequest("lookup-token", session, {
            method: "POST", body: JSON.stringify({ accessor }),
          });
          if (belongsToApp(lookup.data, app)) {
            await vaultRequest("revoke-token", session, {
              method: "POST", body: JSON.stringify({ accessor }),
            });
          }
        } catch (cause) {
          if (!(cause instanceof VaultError && [400, 404].includes(cause.status))) throw cause;
        }
      }
      await vaultRequest(`metadata/${app}`, session, { method: "DELETE" });
      setApp("");
      setFields([]);
      setTokens([]);
      setSavedFields([]);
      setNotice(`Deleted ${appLabel}.`);
      await refreshApps(session);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function renameApp(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError("");
    try {
      const name = validatePathSegment(newApp.trim());
      if (apps.some((path) => path !== app && (appNames[path] || path) === name)) {
        throw new Error("An app with this name already exists.");
      }

      const metadata = await vaultRequest(`metadata/${app}`, session);
      await vaultRequest(`metadata/${app}`, session, {
        method: "POST",
        body: JSON.stringify({
          custom_metadata: {
            ...metadata.data.custom_metadata,
            vaultemort_name: name,
          },
        }),
      });
      setAppNames((current) => ({ ...current, [app]: name }));
      closeModal();
      setNotice(`Renamed app to ${name}.`);
      await refreshApps(session);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function createToken(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError("");
    try {
      const policyName = `vaultemort-app-${app}`;
      await vaultRequest(`app-policy/${app}`, session, {
        method: "PUT",
        body: JSON.stringify({ policy: applicationPolicy(app) }),
      });

      const options: Record<string, unknown> = {
        display_name: tokenName.trim() || app,
        policies: [policyName],
        no_default_policy: true,
        no_parent: true,
        meta: { vaultemort_app: app },
      };
      if (tokenHours === "periodic") {
        options.period = "24h";
        options.renewable = true;
      } else {
        options.ttl = `${tokenHours}h`;
        options.explicit_max_ttl = `${tokenHours}h`;
        options.renewable = false;
      }

      const response = await vaultRequest("tokens", session, {
        method: "POST",
        body: JSON.stringify(options),
      });
      setCreatedToken(response.auth.client_token);
      if (tokenHours === "periodic") {
        setNotice(`Token created. Renew within ${response.auth.lease_duration} seconds to keep it active.`);
      } else {
        setNotice(`Token created. Expires in ${response.auth.lease_duration} seconds.`);
      }
      await refreshTokens(app, session);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function revokeToken(accessor: string) {
    setBusy(true);
    setError("");
    try {
      const lookup = await vaultRequest("lookup-token", session, {
        method: "POST", body: JSON.stringify({ accessor }),
      });
      if (!belongsToApp(lookup.data, app)) throw new Error("Token does not belong to this app.");
      await vaultRequest("revoke-token", session, {
        method: "POST",
        body: JSON.stringify({ accessor }),
      });
      setNotice("Token revoked.");
      await refreshTokens(app, session);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  function updateField(index: number, changes: Partial<SecretField>) {
    setFields((current) => current.map((field, position) => {
      if (position === index) return { ...field, ...changes };
      return field;
    }));
  }

  const visibleApps = apps.filter((path) => (appNames[path] || path).includes(filter));
  const selectedUsage = historyToken && usage[historyToken.accessor];
  const notifications = (
    <div className="toasts" aria-label="Notifications">
      {error && <div role="alert" className="toast error">
        <span>{error}</span><button aria-label="Dismiss error" onClick={() => setError("")}>×</button>
      </div>}
      {notice && <div role="status" className="toast">
        <span>{notice}</span><button aria-label="Dismiss notification" onClick={() => setNotice("")}>×</button>
      </div>}
    </div>
  );

  return (
    <div className="shell">
      <a className="skip-link" href="#main">Skip to content</a>
      <header className="topbar">
        <span className="brand">
          <img src="/vaultemort-icon.png" alt="" width={32} height={32} />
          Vaultemort
        </span>
        <nav aria-label="Account">
          <a href="#/" aria-current={!showGuide ? "page" : undefined} onClick={() => openApp("")}>Apps</a>
          <a href="#/fetch-secrets" aria-current={showGuide ? "page" : undefined}>Usage</a>
          {session && <button disabled={busy} onClick={logout}>Sign out</button>}
        </nav>
      </header>
      {!modal && notifications}

      {showGuide ? (
        <FetchSecrets app={app} apps={apps} names={appNames} />
      ) : !session ? (
        <main id="main" className="login">
          <h1>Sign in to Vaultemort.</h1>
          <p className="muted" role="status">{sealStatus}</p>
          <form onSubmit={login}>
            <label>Login method
              <select value={loginMethod} onChange={(event) => setLoginMethod(event.target.value)}>
                <option value="userpass">Vault username & password</option>
                <option value="token">Vault token</option>
              </select>
            </label>
            {loginMethod === "userpass" ? <>
              <label>Username<input autoComplete="username" required value={username} onChange={(event) => setUsername(event.target.value)} /></label>
              <label>Password<input type="password" autoComplete="current-password" required value={password} onChange={(event) => setPassword(event.target.value)} /></label>
            </> : (
              <label>Token<input type="password" autoComplete="off" required value={loginToken} onChange={(event) => setLoginToken(event.target.value)} /></label>
            )}
            <button className="primary" disabled={busy}>{busy ? "Signing in…" : "Open your vault"}</button>
          </form>
        </main>
      ) : (
        <main id="main" className="workspace">
          {!app ? <>
            <h1>Apps</h1>
            <div className="app-controls">
              <input className="app-search" aria-label="Filter apps" placeholder="Find an app…" value={filter} onChange={(event) => setFilter(event.target.value)} />
              <button className="primary" onClick={() => setModal("app")}>Create app</button>
            </div>
            <div className="app-list">
              {visibleApps.map((name) => (
                <button className="app" key={name} onClick={() => openApp(name)}>
                  <span>{appNames[name] || name}</span><span aria-hidden="true">→</span>
                </button>
              ))}
              {apps.length === 0 && <div className="empty"><h2>No apps yet.</h2><p className="muted">Create an app to start adding secrets.</p></div>}
              {apps.length > 0 && visibleApps.length === 0 && <p className="muted">No apps match your search.</p>}
            </div>
          </> : <>
            <button className="back" disabled={busy} onClick={() => openApp("")}>← All apps</button>
            <div className="heading">
              <div>
                <h1>{appLabel}</h1>
                <p className="hint">{version ? `Version ${version}` : "Loading…"}{dirty && " · Unsaved changes"}</p>
              </div>
              <div className="actions">
                <button disabled={busy || loading} onClick={() => {
                  setNewApp(appLabel);
                  setModal("rename");
                }}>Rename app</button>
                <button className="primary" disabled={busy || loading || !editorReady || !dirty} onClick={saveSecrets}>Save secrets</button>
              </div>
            </div>
            <section className="card" aria-labelledby="secrets-title">
              <div className="toolbar">
                <h2 id="secrets-title">Secrets <span className="muted">({fields.length})</span></h2>
                <button disabled={loading || busy} onClick={() => setShowValues(!showValues)}>{showValues ? "Hide values" : "Reveal values"}</button>
              </div>
              {loading && <p role="status">Loading secrets…</p>}
              <fieldset disabled={loading || busy || !editorReady}>
                {fields.map((field, index) => (
                  <div className="secret-row" key={index}>
                    <input aria-label={`Secret ${index + 1} name`} placeholder="API_KEY" spellCheck={false} value={field.name}
                      onChange={(event) => updateField(index, { name: event.target.value })} />
                    {showValues ? (
                      <input type="text" aria-label={`Secret ${index + 1} value`} autoComplete="off" spellCheck={false} value={field.value}
                        onChange={(event) => updateField(index, { value: event.target.value })} />
                    ) : <div className="masked">••••••••••••••••</div>}
                    <button className="remove-secret" aria-label={`Remove secret ${index + 1}`} onClick={() => {
                      const name = field.name || `secret ${index + 1}`;
                      if (!window.confirm(`Remove ${name}? Save changes to apply the removal.`)) return;
                      setFields(fields.filter((_, position) => position !== index));
                    }}>×</button>
                  </div>
                ))}
                {!loading && fields.length === 0 && <p className="muted">No secrets yet.</p>}
                <button onClick={() => {
                  setFields([...fields, { name: "", value: "" }]);
                  setShowValues(true);
                }}>+ Add secret</button>
              </fieldset>
            </section>
            <section className="access" aria-labelledby="tokens-title">
              <div className="toolbar">
                <h2 id="tokens-title">Tokens</h2>
                <div className="actions">
                  <button disabled={busy || loading || !version} onClick={() => setModal("token")}>Create token</button>
                </div>
              </div>
              <p className="muted">Read-only access to this app. Token values are shown only when created.</p>
              {usageError && <p className="token-error" role="alert">Usage history unavailable: {usageError}</p>}
              {usageTruncated && <p className="hint">Activity covers the most recent 32 MiB of the current audit log. Older uses may not appear.</p>}
              {tokensLoading ? <p role="status">Loading tokens…</p> : tokensError ? (
                <p role="alert" className="token-error">{tokensError}</p>
              ) : tokens.length === 0 ? <p className="hint">No active tokens.</p> : (
                <div className="token-table">
                  <table>
                    <caption className="sr-only">Active tokens for {appLabel}</caption>
                    <thead><tr><th>Name / accessor</th><th>Created</th><th>Expires / renew by</th><th>Last used</th><th><span className="sr-only">Actions</span></th></tr></thead>
                    <tbody>{tokens.map((token) => (
                      <tr key={token.accessor}>
                        <td><span>{token.display_name}</span><code>{token.accessor}</code></td>
                        <td>{new Date(token.creation_time * 1000).toLocaleString()}</td>
                        <td>
                          {token.period ? <span>No fixed expiry · renewal required</span> : null}
                          {token.expire_time ? <span>{new Date(token.expire_time).toLocaleString()}</span> : <span>No expiry</span>}
                        </td>
                        <td>
                          {usageLoading ? "Loading…" : usageError ? "Unavailable" : usage[token.accessor]?.last_used ? (
                            <time dateTime={usage[token.accessor].last_used!}>{new Date(usage[token.accessor].last_used!).toLocaleString()}</time>
                          ) : "No recorded use"}
                        </td>
                        <td><div className="actions">
                          <button disabled={busy || usageLoading || !!usageError} onClick={() => {
                            setHistoryToken(token);
                            setModal("history");
                          }}>History</button>
                          <button className="danger" disabled={busy} onClick={() => void revokeToken(token.accessor)}>Revoke</button>
                        </div></td>
                      </tr>
                    ))}</tbody>
                  </table>
                </div>
              )}
            </section>
            <div className="danger-zone">
              <button className="danger" disabled={busy || loading} onClick={deleteApp}>Delete app & all history</button>
            </div>
          </>}
        </main>
      )}

      {modal === "app" && <Modal title="Create app" busy={busy} onClose={closeModal}>
        <form onSubmit={createApp}>
          <label>App name<input autoFocus required maxLength={63} placeholder="website" value={newApp} onChange={(event) => setNewApp(event.target.value)} /></label>
          <p className="hint">Lowercase letters, numbers, hyphens, and underscores.</p>
          <button className="primary" disabled={busy}>{busy ? "Creating…" : "Create app"}</button>
        </form>
        {notifications}
      </Modal>}
      {modal === "rename" && <Modal title="Rename app" busy={busy} onClose={closeModal}>
        <form onSubmit={renameApp}>
          <label>App name<input autoFocus required maxLength={63} value={newApp} onChange={(event) => setNewApp(event.target.value)} /></label>
          <p className="hint">Changes the display name. The Vault path <code>apps/{app}</code>, existing tokens, and secret history stay the same.</p>
          <button className="primary" disabled={busy || newApp.trim() === appLabel}>{busy ? "Renaming…" : "Rename app"}</button>
        </form>
        {notifications}
      </Modal>}
      {modal === "token" && <Modal title="Create token" busy={busy} onClose={closeModal}>
        {createdToken ? <div className="token-result">
          <label>Copy your token now<textarea autoFocus readOnly rows={4} value={createdToken} onFocus={(event) => event.target.select()} /></label>
          <p className="hint">You can list and revoke this token later, but cannot retrieve its value again.</p>
          <button className="primary" disabled={busy} onClick={closeModal}>Done</button>
        </div> : <form onSubmit={createToken}>
          <label>Name<input autoFocus required maxLength={128} placeholder="Production server" value={tokenName} onChange={(event) => setTokenName(event.target.value)} /></label>
          <label>Lifetime
            <select value={tokenHours} onChange={(event) => setTokenHours(event.target.value)}>
              <option value="1">1 hour</option>
              <option value="24">24 hours</option>
              <option value="168">7 days</option>
              <option value="720">30 days</option>
              <option value="periodic">No fixed expiry (renewable)</option>
            </select>
          </label>
          {tokenHours === "periodic" ? (
            <p className="hint">This token can last indefinitely if your app renews it before each 24-hour lease expires using POST /v1/auth/token/renew-self. Vault may grant a shorter lease; use the returned lease duration. Vault Agent can handle renewal.</p>
          ) : <p className="hint">Vault may shorten the requested lifetime. The token remains valid when you sign out.</p>}
          <button className="primary" disabled={busy}>{busy ? "Creating…" : "Create token"}</button>
        </form>}
        {notifications}
      </Modal>}
      {modal === "history" && historyToken && <Modal title="Token usage history" busy={false} onClose={closeModal}>
        <p>{historyToken.display_name}</p>
        <p className="hint">Latest 50 recorded requests, newest first. Includes successful requests, renewals, and denied attempts. Activity is a snapshot from when this app was opened.</p>
        {usageTruncated && <p className="hint">Only the most recent 32 MiB of the current audit file was scanned.</p>}
        {selectedUsage && selectedUsage.events.length > 0 ? (
          <ol className="usage-list">
            {selectedUsage.events.map((event, index) => (
              <li key={`${event.time}-${index}`}>
                <div className="usage-heading"><time dateTime={event.time}>{new Date(event.time).toLocaleString()}</time><span className={`usage-outcome ${event.outcome}`}>{event.outcome}</span></div>
                <p><code>{event.operation} {event.path}</code></p>
              </li>
            ))}
          </ol>
        ) : <p className="empty">No use recorded in the available audit history.</p>}
        {selectedUsage?.has_more && <p className="hint">Showing the latest 50 requests. Older entries remain in the audit file.</p>}
        <p className="hint">History starts when auditing was enabled. Rotated files and activity before auditing are not included.</p>
        <button className="primary" onClick={closeModal}>Done</button>
      </Modal>}
      <footer>Vaultemort</footer>
    </div>
  );
}

createRoot(document.getElementById("root")!).render(<Vaultemort />);
