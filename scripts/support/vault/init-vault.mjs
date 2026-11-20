import { createInterface } from "node:readline/promises";
import { setTimeout as sleep } from "node:timers/promises";
import { unsealVault } from "./unseal-vault.mjs";
import { callVault, run, runOnVaultMachine } from "./vault-machine.mjs";

async function main() {
  // Algorithm:
  // 1. Initialize and unseal Vault
  // 2. Read setup credentials
  // 3. Configure audit devices
  // 4. Enable KV and user login
  // 5. Configure the admin account
  // 6. Configure Vault backups
  // 7. Publish readiness
  // 8. Save token and redeploy Vault
  const bitwardenItem = process.argv[2] ?? "[vault keys] vaultemort";

  // ==================== 1. Initialize and unseal Vault ====================
  const initStatus = callVault("GET", "sys/init");
  if (initStatus.initialized) {
    console.log("Vault already initialized.");
  } else {
    console.log("Save the unseal shares and initial root token outside this Machine.");
    process.stdout.write(runOnVaultMachine("vault operator init -address=http://127.0.0.1:8200"));
    await ask(
      `Save the unseal shares as hidden fields share-1, share-2, ... in Bitwarden item '${bitwardenItem}', then press Enter. `,
    );
  }
  unsealVault(bitwardenItem);

  // ==================== 2. Read setup credentials ====================
  const setupToken = process.env.VAULT_TOKEN || (await ask("Vault setup token: ", { hidden: true }));
  if (!setupToken) {
    throw new Error("A Vault setup token is required.");
  }

  const adminPassword = await ask("Password for vaultemort-admin: ", { hidden: true });
  if (!adminPassword) {
    throw new Error("A password is required.");
  }

  // ==================== 3. Configure audit devices ====================
  const auditDevices = callVault("GET", "sys/audit", { token: setupToken }).data;
  const auditFilePath = "/mnt/persistent_volume/audit/vault.json";

  const fileAudit = auditDevices["file/"];
  if (!fileAudit) {
    callVault("PUT", "sys/audit/file", {
      token: setupToken,
      body: { type: "file", options: { file_path: auditFilePath, mode: "0600" } },
    });
  } else if (fileAudit.type !== "file" || fileAudit.options.file_path !== auditFilePath) {
    throw new Error(`The existing file/ audit device does not write to ${auditFilePath}.`);
  }

  const platformAudit = auditDevices["platform/"];
  if (!platformAudit) {
    callVault("PUT", "sys/audit/platform", {
      token: setupToken,
      body: { type: "file", options: { file_path: "stdout" } },
    });
  } else if (platformAudit.type !== "file" || platformAudit.options.file_path !== "stdout") {
    throw new Error("The existing platform/ audit device does not write to stdout.");
  }

  // ==================== 4. Enable KV and user login ====================
  const appsMount = callVault("GET", "sys/mounts", { token: setupToken }).data["apps/"];
  if (!appsMount) {
    callVault("POST", "sys/mounts/apps", {
      token: setupToken,
      body: { type: "kv", options: { version: "2" } },
    });
  } else if (appsMount.type !== "kv" || appsMount.options?.version !== "2") {
    throw new Error("The existing apps/ mount is not KV v2.");
  }

  const authMethods = callVault("GET", "sys/auth", { token: setupToken }).data;
  if (!authMethods["userpass/"]) {
    callVault("POST", "sys/auth/userpass", { token: setupToken, body: { type: "userpass" } });
  }

  // ==================== 5. Configure the admin account ====================
  const adminPolicy = `path "apps/data/*" {
  capabilities = ["create", "read", "update", "delete"]
}

path "apps/metadata" {
  capabilities = ["list"]
}

path "apps/metadata/*" {
  capabilities = ["create", "read", "update", "list", "delete"]
}

path "sys/policies/acl/vaultemort-*" {
  capabilities = ["create", "read", "update"]
}

path "auth/token/create" {
  capabilities = ["create", "update", "sudo"]
}

path "auth/token/revoke-accessor" {
  capabilities = ["update"]
}

path "auth/token/accessors" {
  capabilities = ["list", "sudo"]
}

path "auth/token/lookup-accessor" {
  capabilities = ["update"]
}

path "sys/audit-hash/file" {
  capabilities = ["update"]
}
`;
  callVault("PUT", "sys/policies/acl/vaultemort-admin", { token: setupToken, body: { policy: adminPolicy } });

  callVault("POST", "auth/userpass/users/vaultemort-admin", {
    token: setupToken,
    body: { password: adminPassword, policies: "vaultemort-admin", token_ttl: "1h", token_max_ttl: "8h" },
  });

  // ==================== 6. Configure Vault backups ====================
  const backupPolicy = `path "sys/storage/raft/snapshot" {
  capabilities = ["read"]
}

path "auth/token/renew-self" {
  capabilities = ["update"]
}
`;
  callVault("PUT", "sys/policies/acl/vaultemort-backup", { token: setupToken, body: { policy: backupPolicy } });

  const backupTokenResponse = callVault("POST", "auth/token/create", {
    token: setupToken,
    body: {
      display_name: "vault-backup",
      policies: ["vaultemort-backup"],
      no_default_policy: true,
      no_parent: true,
      period: "720h",
    },
  });
  console.log(`VAULT_BACKUP_TOKEN=${backupTokenResponse.auth.client_token}`);

  // ==================== 7. Publish readiness ====================
  runOnVaultMachine(`sh -c 'touch "$PERSISTENT_VOLUME_PATH/public-ready"'`);
  console.log("Vaultemort is configured. Sign in with your Vault username and password.");

  // ==================== 8. Save token and redeploy Vault ====================
  const backupToken = await ask("Paste the backup token value for Fly Secrets (Enter to skip): ", {
    hidden: true,
  });
  if (!backupToken) {
    return;
  }

  process.stdout.write(
    run('fly secrets import --stage --config "$FLY_CONFIG"', {
      input: `VAULT_BACKUP_TOKEN=${backupToken}\n`,
    }),
  );

  console.log("Applying Fly secrets and restarting the Machine...");
  run('fly secrets deploy --config "$FLY_CONFIG"', { output: "inherit" });

  console.log("Waiting for Vault to respond after the restart...");
  let vaultResponds = false;
  for (let attempt = 1; attempt <= 30; attempt++) {
    try {
      runOnVaultMachine("curl -fsS --max-time 2 http://127.0.0.1:8200/v1/sys/seal-status");
      vaultResponds = true;
      break;
    } catch {
      await sleep(2000);
    }
  }
  if (!vaultResponds) {
    throw new Error("Vault did not respond after the restart. Check the Fly logs before trying to unseal.");
  }

  console.log("Unsealing Vault again with the shares from Bitwarden.");
  unsealVault(bitwardenItem);
}

await main();

// support

// With terminal: false the terminal itself echoes typed text, so `stty -echo` can hide it.
// Node restores the original terminal settings when it exits, even after Ctrl+C.
async function ask(question, { hidden = false } = {}) {
  const terminal = createInterface({ input: process.stdin, output: process.stdout, terminal: false });
  if (hidden) {
    run("stty -echo", { output: "inherit" });
  }

  const answer = await terminal.question(question);

  if (hidden) {
    run("stty echo", { output: "inherit" });
    console.log();
  }
  terminal.close();
  return answer;
}
