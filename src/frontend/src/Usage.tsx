import { useState } from "react";
import hljs from "highlight.js/lib/core";
import bash from "highlight.js/lib/languages/bash";
import { useTranslation } from "./i18n";

hljs.registerLanguage("bash", bash);
hljs.registerLanguage("hcl", (syntax) => ({
  keywords: { keyword: "auto_auth method config env_template exec", literal: "true false null" },
  contains: [
    syntax.QUOTE_STRING_MODE,
    syntax.HASH_COMMENT_MODE,
    syntax.C_LINE_COMMENT_MODE,
    syntax.C_BLOCK_COMMENT_MODE,
    syntax.NUMBER_MODE,
    { scope: "attr", match: /\b[a-zA-Z_]\w*(?=\s*=)/ },
  ],
}));

function highlightExample(code: string) {
  const heredoc = code.match(/^([\s\S]*?<<'EOF'\n)([\s\S]*?)(^EOF\b[\s\S]*)$/m);
  if (!heredoc) return hljs.highlight(code, { language: "bash" }).value;

  const [, scriptBefore, hclConfig, scriptAfter] = heredoc;
  return hljs.highlight(scriptBefore, { language: "bash" }).value
    + hljs.highlight(hclConfig, { language: "hcl" }).value
    + hljs.highlight(scriptAfter, { language: "bash" }).value;
}

function CodeExample({ title, children }: { title: string; children: string }) {
  const { t } = useTranslation();
  const [status, setStatus] = useState("");

  async function copy() {
    try {
      await navigator.clipboard.writeText(children);
      setStatus("Copied");
    } catch {
      setStatus("Select the code to copy it.");
    }
  }

  return (
    <section className="code-example">
      <div className="code-heading">
        <h2>{title}</h2>
        <div className="actions">
          <span className="hint" role="status">{t(status)}</span>
          <button onClick={copy} aria-label={t("Copy {name}", { name: title })}>{t("Copy")}</button>
        </div>
      </div>
      <pre tabIndex={0}><code dangerouslySetInnerHTML={{ __html: highlightExample(children) }} /></pre>
    </section>
  );
}

export function Usage({ app, apps, names }: {
  app: string;
  apps: string[];
  names: Record<string, string>;
}) {
  const { t } = useTranslation();
  const [chosenApp, setChosenApp] = useState(app);
  const appPath = chosenApp || apps[0] || "website";
  const vaultUrl = new URL(window.location.origin);
  vaultUrl.port = vaultUrl.protocol === "https:" ? "8443" : "8200";
  const vaultAddress = vaultUrl.origin;

  return (
    <main id="main" className="workspace guide">
      <a className="back" href="#/">{t("← Back to apps")}</a>
      <div>
        <h1>{t("Usage")}</h1>
        <p className="muted guide-intro">{t("Create an app token in the app’s Tokens section and set its value as")} <code>VAULT_TOKEN</code>{t(". Set your Vaultemort address below, then map your secrets and start the app:")}</p>
      </div>
      {apps.length > 0 && <label className="guide-app">{t("App")}
        <select value={appPath} onChange={(event) => setChosenApp(event.target.value)}>
          {apps.map((path) => <option key={path} value={path}>{names[path] || path}</option>)}
        </select>
      </label>}
      <CodeExample title="Vault Agent">{`mkdir -p /run/vaultemort-demo
printf '%s' "$VAULT_TOKEN" > /run/vaultemort-demo/token

cat > /run/vaultemort-demo/agent.hcl <<'EOF'
auto_auth {
  method "token_file" {
    config = {
      token_file_path = "/run/vaultemort-demo/token"
    }
  }
}

env_template "API_KEY" {
  contents = "{{ with secret \\"apps/data/${appPath}\\" }}{{ .Data.data.API_KEY }}{{ end }}"
  error_on_missing_key = true
}

env_template "DATABASE_URL" {
  contents = "{{ with secret \\"apps/data/${appPath}\\" }}{{ .Data.data.DATABASE_URL }}{{ end }}"
  error_on_missing_key = true
}

exec {
  command = ["./production-bootstrap.sh"]
  restart_on_secret_changes = "always"
}
EOF

vault agent -address="${vaultAddress}" -config=/run/vaultemort-demo/agent.hcl`}</CodeExample>
      <CodeExample title="Vault CLI + jq">{`SECRETS=$(vault kv get -address="${vaultAddress}" -format=json -mount=apps "${appPath}")
API_KEY=$(printf '%s' "$SECRETS" | jq -er '.data.data.API_KEY | strings')
DATABASE_URL=$(printf '%s' "$SECRETS" | jq -er '.data.data.DATABASE_URL | strings')

API_KEY="$API_KEY" \\
DATABASE_URL="$DATABASE_URL" \\
./production-bootstrap.sh`}</CodeExample>
    </main>
  );
}
