const rootSetup = `unset VAULTEMORT_TOKEN
vaultemort generate-admin        # Save the root token
read -rsp 'Paste the root token: ' VAULTEMORT_TOKEN
echo                             # End the hidden prompt
export VAULTEMORT_TOKEN
export VAULTEMORT_URI="$HOME/hogvaults-vault/vaultemort.json"

vaultemort publish --no-confirm  # Initialize offline
vaultemort generate-admin        # Save the delegated admin token and ID
vaultemort add-admin '<ADMIN_ID>' # Authorize the ID using the root token
vaultemort agent                 # Leave running for the first sync`;

// Highlight the fixed example as text so it can be selected and copied as plain shell commands.
const fragments = rootSetup.split(/(#[^\n]*|'[^']*'|"[^"]*"|^vaultemort [\w-]+|^unset|^export|^read|^echo)/gm);

export function GuidesView() {
  return (
    <main id="main" className="guides">
      <h1>Guides</h1>
      <section aria-labelledby="root-guide">
        <h2 id="root-guide">Set up a vault as root</h2>
        <p>
          Create a vault, enroll an admin, and keep the root agent online for the first sync.
          Run these commands in the same Bash session with Vaultemort installed, replacing the placeholders with the printed values.
        </p>
        <pre aria-label="Shell commands for root setup"><code>{fragments.map((text, index) => {
          if (index % 2 === 0) return text;
          let color = "shell-command";
          if (text.startsWith("#")) color = "shell-comment";
          if (/^['"]/.test(text)) color = "shell-value";
          return <span key={index} className={color}>{text}</span>;
        })}</code></pre>
        <p>
          For a new Hogvaults instance, keep the root agent running and sign in with the delegated admin token
          (the root token cannot reach its own agent). Open <strong>Members</strong>, select <strong>Generate Member</strong>,
          check <strong>Run a persistent node on this server</strong>, then select <strong>Reload Vault from Peers</strong> so the node stores the vault.
          Once the node shows online, stop the root agent, run <code>unset VAULTEMORT_TOKEN</code>, and store the root token offline.
        </p>
      </section>
    </main>
  );
}
