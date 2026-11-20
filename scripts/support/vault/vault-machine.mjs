import { spawnSync } from "node:child_process";
import path from "node:path";

export const flyConfig = path.join(import.meta.dirname, "../../../fly.production.toml");

// support

export function run(command, { input, env = {}, output = "pipe" } = {}) {
  let stdin = "inherit";
  if (input !== undefined) {
    stdin = "pipe";
  }

  const result = spawnSync(command, {
    shell: true,
    input,
    env: { ...process.env, FLY_CONFIG: flyConfig, ...env },
    stdio: [stdin, output, "inherit"],
    encoding: "utf8",
  });
  if (result.status !== 0) {
    process.stderr.write(result.stdout ?? "");
    throw result.error ?? new Error(`${command} failed`);
  }
  return result.stdout ?? "";
}

export function runOnVaultMachine(remoteCommand, { input } = {}) {
  return run('fly ssh console --config "$FLY_CONFIG" --process-group state -C "$VAULT_COMMAND"', {
    input,
    env: { VAULT_COMMAND: remoteCommand },
  });
}

export function callVault(method, vaultPath, { token, body } = {}) {
  console.log(`Vault: ${method} /v1/${vaultPath}`);
  // curl reads the whole request from stdin, so tokens and secrets never appear in process arguments.
  // JSON string quoting is also valid curl config quoting for these values.
  const curlConfig = [
    `url = ${JSON.stringify(`http://127.0.0.1:8200/v1/${vaultPath}`)}`,
    `request = ${JSON.stringify(method)}`,
  ];
  if (token) {
    curlConfig.push(`header = ${JSON.stringify(`X-Vault-Token: ${token}`)}`);
  }
  if (body) {
    curlConfig.push(`data-raw = ${JSON.stringify(JSON.stringify(body))}`);
  }

  const response = runOnVaultMachine("curl --silent --show-error --fail-with-body --config -", {
    input: curlConfig.join("\n"),
  });
  if (response === "") {
    return null;
  }
  return JSON.parse(response);
}
