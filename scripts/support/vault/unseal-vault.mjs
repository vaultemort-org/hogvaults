import { callVault, run } from "./vault-machine.mjs";

export function main(bitwardenItem = process.argv[2] ?? "[vault keys] vaultemort") {
  // Algorithm:
  // 1. Check Vault seal status
  // 2. Sync Bitwarden
  // 3. Read and submit unseal shares
  // ==================== 1. Check Vault seal status ====================
  const sealStatus = callVault("GET", "sys/seal-status");
  if (sealStatus.sealed === false) {
    console.log("Vault is already unsealed.");
    return;
  }

  // ==================== 2. Sync Bitwarden ====================
  console.log("Syncing Bitwarden.");
  run("bw sync");

  // ==================== 3. Read and submit unseal shares ====================
  console.log("Reading unseal shares from Bitwarden.");
  const item = JSON.parse(run('bw get item "$BITWARDEN_ITEM"', {
    env: { BITWARDEN_ITEM: bitwardenItem },
  }));
  const shares = (item.fields ?? [])
    .filter((field) => field.name.startsWith("share-"))
    .map((field) => field.value);

  for (const share of shares) {
    const unsealStatus = callVault("PUT", "sys/unseal", { body: { key: share } });
    if (unsealStatus.sealed === false) {
      console.log("Vault unsealed.");
      return;
    }
  }

  throw new Error(
    `Vault is still sealed. Check the share-1, share-2, ... fields in Bitwarden item '${bitwardenItem}'.`,
  );
}

export { main as unsealVault };

if (import.meta.main) main();
