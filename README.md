<p align="center">
  <img src="./.readmeAssets/hogvaults-logo.png" alt="Hogvaults logo" width="400" />
</p>

# Hogvaults

## Development

```bash
./scripts/run-dev-env-docker.sh
```

## Production Vault setup

Store hidden fields `share-1`, `share-2`, ... and `root-token` in the Bitwarden item; setup saves the backup token to Fly automatically.

Each script logs in or unlocks Bitwarden, then locks it when finished.

```bash
./scripts/run-dev-env-docker.sh shell ./scripts/init-vault.sh '[vault keys] hogvaults'
# After a restart or deployment:
./scripts/run-dev-env-docker.sh shell ./scripts/unseal-vault.sh '[vault keys] hogvaults'
```

## Native Vault UI

Run these in separate terminals, open http://localhost:1337/ui/, and stop both commands when finished.

```bash
# Terminal 1
NO_PORT=1 ./scripts/run-dev-env-docker.sh shell fly ssh console -a hogvaults --process-group state --pty -C 'caddy reverse-proxy --from http://:18200 --to http://127.0.0.1:8200'

# Terminal 2
./scripts/run-dev-env-docker.sh shell fly proxy 8000:18200 state.process.hogvaults.internal -a hogvaults --bind-addr 0.0.0.0
```

## Deployment

Provision the `hogvaults` Fly app with a new `persistent_volume` in `nrt`, and
configure GitHub's `FLY_ACCESS_TOKEN` for that app. Deploy the state process and
complete the Production Vault setup before using the UI.

Use a fresh Vault volume. Earlier volumes and snapshots use different policy
names and metadata keys for apps and their tokens.

The UI deploys from `master`; state deploys through a manual GitHub Actions trigger.
Redeploying state requires unsealing Vault.

## Ports

```text
app:
1337 - Hogvaults UI and backend, public HTTPS (internal: 8000)

state:
8443 - Caddy limited Vault API, public HTTPS (internal: 8000)
8002 - Rust vault_audit_api (private Fly network only)
8003 - Caddy dashboard Vault API and health checks (private Fly network only)
8200 - Vault API (localhost only)
8201 - Vault cluster traffic (localhost only)
```

## Restore a backup

Restore only snapshots created by Hogvaults.

```bash
./scripts/run-dev-env-docker.sh fly-shell ./production-server-scripts/restore-production-db.sh
```
