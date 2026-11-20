# Vaultemort

## Development

```bash
./scripts/run-dev-env-docker.sh
```

## Production Vault setup

Store hidden fields `share-1`, `share-2`, ... and `root-token` in the Bitwarden item; setup saves the backup token to Fly automatically.

Each script logs in or unlocks Bitwarden, then locks it when finished.

```bash
./scripts/run-dev-env-docker.sh shell ./scripts/init-vault.sh '[vault keys] vaultemort'
# After a restart or deployment:
./scripts/run-dev-env-docker.sh shell ./scripts/unseal-vault.sh '[vault keys] vaultemort'
```

## Deployment

The UI deploys from `master`; state deploys through a manual GitHub Actions trigger.
Redeploying state requires unsealing Vault.

## Ports

```text
app:
1337 - Vaultemort UI and backend, public HTTPS (internal: 8000)

state:
8443 - Caddy limited Vault API, public HTTPS (internal: 8000)
8002 - Rust vault_audit_api (private Fly network only)
8003 - Caddy dashboard Vault API and health checks (private Fly network only)
8200 - Vault API (localhost only)
8201 - Vault cluster traffic (localhost only)
```

## Restore a backup

```bash
./scripts/run-dev-env-docker.sh fly-shell ./production-server-scripts/restore-production-db.sh
```
