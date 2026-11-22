import { useEffect, useRef, useState, type FormEvent, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import {
  jsonRequest,
  parseSecretJson,
  vaultRequest,
  type SecretField,
} from "./vault";
import "./styles.css";
import { Usage } from "./Usage";
import { LanguageProvider, useTranslation } from "./i18n";

const VAULT_LOOKUP_BATCH_SIZE = 8;
const USAGE_ACCESSORS_PER_REQUEST = 100;

type AppToken = {
  accessor: string;
  display_name: string;
  creation_time: number;
  expire_time: string | null;
  period?: number;
};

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
  const { t } = useTranslation();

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
        <button aria-label={t("Close dialog")} disabled={busy} onClick={onClose}>×</button>
      </div>
      {children}
    </dialog>
  );
}

function Vaultemort() {
  const { language, setLanguage, t } = useTranslation();
  const [theme, setTheme] = useState<"light" | "dark">(() => {
    const savedTheme = localStorage.getItem("vaultemort-theme");
    if (savedTheme === "light" || savedTheme === "dark") return savedTheme;
    if (window.matchMedia("(prefers-color-scheme: dark)").matches) return "dark";
    return "light";
  });
  const [showGuide, setShowGuide] = useState(window.location.hash === "#/usage");
  const [session, setSession] = useState("");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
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
    document.documentElement.dataset.theme = theme;
    localStorage.setItem("vaultemort-theme", theme);
  }, [theme]);

  useEffect(() => {
    function navigate() {
      if (window.location.hash === "#main") return;
      setShowGuide(window.location.hash === "#/usage");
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
        else setSealStatus("");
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
    const response = await vaultRequest("apps", token);
    const paths: string[] = response.apps;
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
      const response = await vaultRequest(`apps/${selectedApp}/tokens`, token);
      const appTokens: AppToken[] = response.tokens;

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
      const response = await vaultRequest(`login/${encodeURIComponent(username).replace(/%40/g, "@")}`, "", {
        method: "POST",
        body: JSON.stringify({ password }),
      });
      const token = response.auth.client_token;

      setPassword("");
      setSession(token);
      await refreshApps(token);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function logout() {
    if (dirty && !window.confirm(t("Discard unsaved edits and sign out?"))) return;
    setBusy(true);
    try {
      await vaultRequest("session", session, { method: "DELETE" });
    } catch {
      setNotice(t("Signed out locally. Vault could not confirm token revocation."));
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
    if (dirty && !window.confirm(t("Discard unsaved edits?"))) return false;
    setApp(selectedApp);
    setFields([]);
    setSavedFields([]);
    setEditorReady(false);
    return true;
  }

  async function createApp(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError("");
    try {
      const name = newApp.trim();
      const response = await vaultRequest("apps", session, {
        method: "POST",
        body: JSON.stringify({ name }),
      });
      closeModal();
      setApp(response.id);
      setNotice(t("Created {name}.", { name }));
      await refreshApps(session);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function saveSecrets() {
    if (!dirty || !editorReady || busy) return;
    if (!window.confirm(t("Save changes to {name}? This replaces its current set of secrets.", { name: appLabel }))) return;
    setBusy(true);
    setError("");
    try {
      const response = await vaultRequest(`secrets/${app}`, session, {
        method: "POST",
        body: JSON.stringify({ version, secrets: fields }),
      });
      setVersion(response.version);
      setSavedFields(fields);
      setNotice(t("Saved {name}.", { name: appLabel }));
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function deleteApp() {
    if (!window.confirm(t("Permanently delete {name}, including ALL version history?", { name: appLabel }))) return;
    setBusy(true);
    setError("");
    try {
      await vaultRequest(`apps/${app}`, session, { method: "DELETE" });
      setApp("");
      setFields([]);
      setTokens([]);
      setSavedFields([]);
      setNotice(t("Deleted {name}.", { name: appLabel }));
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
      const name = newApp.trim();
      await vaultRequest(`apps/${app}`, session, {
        method: "PATCH",
        body: JSON.stringify({ name }),
      });
      setAppNames((current) => ({ ...current, [app]: name }));
      closeModal();
      setNotice(t("Renamed app to {name}.", { name }));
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
      const response = await vaultRequest(`apps/${app}/tokens`, session, {
        method: "POST",
        body: JSON.stringify({ name: tokenName, expiry: tokenHours }),
      });
      setCreatedToken(response.token);
      if (tokenHours === "periodic") {
        setNotice(t("Token created. Renew within {seconds} seconds to keep it active.", { seconds: response.lease_duration }));
      } else {
        setNotice(t("Token created. Expires in {seconds} seconds.", { seconds: response.lease_duration }));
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
      await vaultRequest(`apps/${app}/tokens/${accessor}`, session, { method: "DELETE" });
      setNotice(t("Token revoked."));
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
    <div className="toasts" aria-label={t("Notifications")}>
      {error && <div role="alert" className="toast error">
        <span>{t(error)}</span><button aria-label={t("Dismiss error")} onClick={() => setError("")}>×</button>
      </div>}
      {notice && <div role="status" className="toast">
        <span>{notice}</span><button aria-label={t("Dismiss notification")} onClick={() => setNotice("")}>×</button>
      </div>}
    </div>
  );

  return (
    <div className="shell">
      <a className="skip-link" href="#main">{t("Skip to content")}</a>
      <header className="topbar">
        <a className="brand" href="/" onClick={(event) => {
          if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
          event.preventDefault();
          if (!openApp("")) return;
          window.history.pushState(null, "", "/");
          setShowGuide(false);
        }}>
          <img src="/vaultemort-logo.png" alt="Vaultemort" width={216} height={48} />
        </a>
        <nav aria-label={t("Account")}>
          {session && <a href="#/" aria-current={!showGuide ? "page" : undefined} onClick={() => openApp("")}>{t("Apps")}</a>}
          {session && <a href="#/usage" aria-current={showGuide ? "page" : undefined}>{t("Usage")}</a>}
          <select className="language-picker" aria-label={t("Language")} value={language} onChange={(event) => setLanguage(event.target.value as "en" | "ja")}>
            <option value="en">English</option>
            <option value="ja">日本語</option>
          </select>
          <button
            className="theme-toggle"
            aria-label={theme === "dark" ? t("Switch to light mode") : t("Switch to dark mode")}
            title={theme === "dark" ? t("Switch to light mode") : t("Switch to dark mode")}
            onClick={() => setTheme(theme === "dark" ? "light" : "dark")}
          >
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              {theme === "dark" ? <>
                <circle cx="12" cy="12" r="4" />
                <path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5" />
              </> : <path d="M20.9 13A9 9 0 0 1 11 3.1 9 9 0 1 0 20.9 13Z" />}
            </svg>
          </button>
          {session && <button disabled={busy} onClick={logout}>{t("Sign out")}</button>}
        </nav>
      </header>
      {!modal && notifications}

      {session && showGuide ? (
        <Usage app={app} apps={apps} names={appNames} />
      ) : !session ? (
        <main id="main" className="login">
          <h1>{t("Sign in to Vaultemort.")}</h1>
          {sealStatus && <p className="muted" role="status">{t(sealStatus)}</p>}
          <form onSubmit={login}>
            <label>{t("Username")}<input autoComplete="username" required value={username} onChange={(event) => setUsername(event.target.value)} /></label>
            <label>{t("Password")}<input type="password" autoComplete="current-password" required value={password} onChange={(event) => setPassword(event.target.value)} /></label>
            <button className="primary" disabled={busy}>{busy ? t("Signing in…") : t("Open your vault")}</button>
          </form>
          <p className="hint">{t("For security, your session is not saved. Reloading this page signs you out.")}</p>
        </main>
      ) : (
        <main id="main" className="workspace">
          {!app ? <>
            <h1>{t("Apps")}</h1>
            <div className="app-controls">
              <input className="app-search" aria-label={t("Filter apps")} placeholder={t("Find an app…")} value={filter} onChange={(event) => setFilter(event.target.value)} />
              <button className="primary" onClick={() => setModal("app")}>{t("Create app")}</button>
            </div>
            <div className="app-list">
              {visibleApps.map((name) => (
                <button className="app" key={name} onClick={() => openApp(name)}>
                  <span>{appNames[name] || name}</span><span aria-hidden="true">→</span>
                </button>
              ))}
              {apps.length === 0 && <div className="empty"><h2>{t("No apps yet.")}</h2><p className="muted"><button className="text-link" onClick={() => setModal("app")}>{t("Create an app")}</button>{t(" to start adding secrets.")}</p></div>}
              {apps.length > 0 && visibleApps.length === 0 && <p className="muted">{t("No apps match your search.")}</p>}
            </div>
          </> : <>
            <button className="back" disabled={busy} onClick={() => openApp("")}>{t("← All apps")}</button>
            <div className="heading">
              <div>
                <h1>{appLabel}</h1>
                <p className="hint">{version ? t("Version {version}", { version }) : t("Loading…")}{dirty && t(" · Unsaved changes")}</p>
              </div>
              <div className="actions">
                <button disabled={busy || loading} onClick={() => {
                  setNewApp(appLabel);
                  setModal("rename");
                }}>{t("Rename app")}</button>
                <button className="primary" disabled={busy || loading || !editorReady || !dirty} onClick={saveSecrets}>{t("Save secrets")}</button>
              </div>
            </div>
            <section className="card" aria-labelledby="secrets-title">
              <div className="toolbar">
                <h2 id="secrets-title">{t("Secrets")} <span className="muted">({fields.length})</span></h2>
                <button disabled={loading || busy} onClick={() => setShowValues(!showValues)}>{showValues ? t("Hide values") : t("Reveal values")}</button>
              </div>
              {loading && <p role="status">{t("Loading secrets…")}</p>}
              <fieldset disabled={loading || busy || !editorReady}>
                {fields.map((field, index) => (
                  <div className="secret-row" key={index}>
                    <input aria-label={t("Secret {number} name", { number: index + 1 })} placeholder="API_KEY" spellCheck={false} value={field.name}
                      onChange={(event) => updateField(index, { name: event.target.value })} />
                    {showValues ? (
                      <input type="text" aria-label={t("Secret {number} value", { number: index + 1 })} autoComplete="off" spellCheck={false} value={field.value}
                        onChange={(event) => updateField(index, { value: event.target.value })} />
                    ) : <div className="masked">••••••••••••••••</div>}
                    <button className="remove-secret" aria-label={t("Remove secret {number}", { number: index + 1 })} onClick={() => {
                      const name = field.name || t("secret {number}", { number: index + 1 });
                      if (!window.confirm(t("Remove {name}? Save changes to apply the removal.", { name }))) return;
                      setFields(fields.filter((_, position) => position !== index));
                    }}>×</button>
                  </div>
                ))}
                {!loading && fields.length === 0 && <p className="muted">{t("No secrets yet.")}</p>}
                <button onClick={() => {
                  setFields([...fields, { name: "", value: "" }]);
                  setShowValues(true);
                }}>{t("+ Add secret")}</button>
              </fieldset>
            </section>
            <section className="access" aria-labelledby="tokens-title">
              <div className="toolbar">
                <h2 id="tokens-title">{t("Tokens")}</h2>
                <div className="actions">
                  <button disabled={busy || loading || !version} onClick={() => setModal("token")}>{t("Create token")}</button>
                </div>
              </div>
              <p className="muted">{t("Read-only access to this app. Token values are shown only when created.")}</p>
              {usageError && <p className="token-error" role="alert">{t("Usage history unavailable:")} {t(usageError)}</p>}
              {usageTruncated && <p className="hint">{t("Activity covers the most recent 32 MiB of the current audit log. Older uses may not appear.")}</p>}
              {tokensLoading ? <p role="status">{t("Loading tokens…")}</p> : tokensError ? (
                <p role="alert" className="token-error">{t(tokensError)}</p>
              ) : tokens.length === 0 ? <p className="hint">{t("No active tokens.")}</p> : (
                <div className="token-table">
                  <table>
                    <caption className="sr-only">{t("Active tokens for {name}", { name: appLabel })}</caption>
                    <thead><tr><th>{t("Name / accessor")}</th><th>{t("Created")}</th><th>{t("Expires / renew by")}</th><th>{t("Last used")}</th><th><span className="sr-only">{t("Actions")}</span></th></tr></thead>
                    <tbody>{tokens.map((token) => (
                      <tr key={token.accessor}>
                        <td><span>{token.display_name}</span><code>{token.accessor}</code></td>
                        <td>{new Date(token.creation_time * 1000).toLocaleString(language)}</td>
                        <td>
                          {token.period ? <span>{t("No fixed expiry · renewal required")}</span> : null}
                          {token.expire_time ? <span>{new Date(token.expire_time).toLocaleString(language)}</span> : <span>{t("No expiry")}</span>}
                        </td>
                        <td>
                          {usageLoading ? t("Loading…") : usageError ? t("Unavailable") : usage[token.accessor]?.last_used ? (
                            <time dateTime={usage[token.accessor].last_used!}>{new Date(usage[token.accessor].last_used!).toLocaleString(language)}</time>
                          ) : t("No recorded use")}
                        </td>
                        <td><div className="actions">
                          <button disabled={busy || usageLoading || !!usageError} onClick={() => {
                            setHistoryToken(token);
                            setModal("history");
                          }}>{t("History")}</button>
                          <button className="danger" disabled={busy} onClick={() => void revokeToken(token.accessor)}>{t("Revoke")}</button>
                        </div></td>
                      </tr>
                    ))}</tbody>
                  </table>
                </div>
              )}
            </section>
            <div className="danger-zone">
              <button className="danger" disabled={busy || loading} onClick={deleteApp}>{t("Delete app & all history")}</button>
            </div>
          </>}
        </main>
      )}

      {modal === "app" && <Modal title={t("Create app")} busy={busy} onClose={closeModal}>
        <form onSubmit={createApp}>
          <label>{t("App name")}<input autoFocus required maxLength={63} value={newApp} onChange={(event) => setNewApp(event.target.value)} /></label>
          <p className="hint">{t("Lowercase letters, numbers, hyphens, and underscores.")}</p>
          <button className="primary" disabled={busy}>{busy ? t("Creating…") : t("Create app")}</button>
        </form>
        {notifications}
      </Modal>}
      {modal === "rename" && <Modal title={t("Rename app")} busy={busy} onClose={closeModal}>
        <form onSubmit={renameApp}>
          <label>{t("App name")}<input autoFocus required maxLength={63} value={newApp} onChange={(event) => setNewApp(event.target.value)} /></label>
          <p className="hint">{t("Changes the display name. The Vault path")} <code>apps/{app}</code>{t(", existing tokens, and secret history stay the same.")}</p>
          <button className="primary" disabled={busy || newApp.trim() === appLabel}>{busy ? t("Renaming…") : t("Rename app")}</button>
        </form>
        {notifications}
      </Modal>}
      {modal === "token" && <Modal title={t("Create token")} busy={busy} onClose={closeModal}>
        {createdToken ? <div className="token-result">
          <label>{t("Copy your token now")}<textarea autoFocus readOnly rows={4} value={createdToken} onFocus={(event) => event.target.select()} /></label>
          <p className="hint">{t("You can list and revoke this token later, but cannot retrieve its value again.")}</p>
          <button className="primary" disabled={busy} onClick={closeModal}>{t("Done")}</button>
        </div> : <form onSubmit={createToken}>
          <label>{t("Name")}<input autoFocus required maxLength={128} placeholder={t("Production server")} value={tokenName} onChange={(event) => setTokenName(event.target.value)} /></label>
          <label>{t("Lifetime")}
            <select value={tokenHours} onChange={(event) => setTokenHours(event.target.value)}>
              <option value="1">{t("1 hour")}</option>
              <option value="24">{t("24 hours")}</option>
              <option value="168">{t("7 days")}</option>
              <option value="720">{t("30 days")}</option>
              <option value="periodic">{t("No fixed expiry (renewable)")}</option>
            </select>
          </label>
          {tokenHours === "periodic" ? (
            <p className="hint">{t("This token can last indefinitely if your app renews it before each 24-hour lease expires using POST /v1/auth/token/renew-self. Vault may grant a shorter lease; use the returned lease duration. Vault Agent can handle renewal.")}</p>
          ) : <p className="hint">{t("Vault may shorten the requested lifetime. The token remains valid when you sign out.")}</p>}
          <button className="primary" disabled={busy}>{busy ? t("Creating…") : t("Create token")}</button>
        </form>}
        {notifications}
      </Modal>}
      {modal === "history" && historyToken && <Modal title={t("Token usage history")} busy={false} onClose={closeModal}>
        <p>{historyToken.display_name}</p>
        <p className="hint">{t("Latest 50 recorded requests, newest first. Includes successful requests, renewals, and denied attempts. Activity is a snapshot from when this app was opened.")}</p>
        {usageTruncated && <p className="hint">{t("Only the most recent 32 MiB of the current audit file was scanned.")}</p>}
        {selectedUsage && selectedUsage.events.length > 0 ? (
          <ol className="usage-list">
            {selectedUsage.events.map((event, index) => (
              <li key={`${event.time}-${index}`}>
                <div className="usage-heading"><time dateTime={event.time}>{new Date(event.time).toLocaleString(language)}</time><span className={`usage-outcome ${event.outcome}`}>{t(event.outcome)}</span></div>
                <p><code>{event.operation} {event.path}</code></p>
              </li>
            ))}
          </ol>
        ) : <p className="empty">{t("No use recorded in the available audit history.")}</p>}
        {selectedUsage?.has_more && <p className="hint">{t("Showing the latest 50 requests. Older entries remain in the audit file.")}</p>}
        <p className="hint">{t("History starts when auditing was enabled. Rotated files and activity before auditing are not included.")}</p>
        <button className="primary" onClick={closeModal}>{t("Done")}</button>
      </Modal>}
      <footer>
        <span>{t("Made with <3 by")} <a href="https://infinition.jp/">Infinition</a></span>
        <span>{t("© 2026–now Vaultemort™")}</span>
      </footer>
    </div>
  );
}

createRoot(document.getElementById("root")!).render(<LanguageProvider><Vaultemort /></LanguageProvider>);
