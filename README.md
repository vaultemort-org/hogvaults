<p align="center">
  <img src="./.readmeAssets/hogvaults-logo.png" alt="Hogvaults logo" width="400" />
</p>

# Hogvaults

## Development

```bash
git submodule update --init vendor/vaultemort
./scripts/run-dev-env-docker.sh
```

In another terminal, open the dev shell to use the pinned Vaultemort CLI:

```bash
NO_PORT=1 ./scripts/run-dev-env-docker.sh shell
vaultemort --version
```

The first invocation prints `Building Vaultemort CLI...` and compiles the CLI.
Later calls run the cached binary until the source changes.

The shell keeps its replica in a separate Docker volume at `/var/lib/vaultemort/vaultemort.json`.
Leave `VAULTEMORT_URI` unset to use it. Save generated tokens separately; shell variables disappear on exit.

## Deployment

Provision the `hogvaults` Fly app with a `persistent_volume` for the `state` process group in `nrt`, and
configure GitHub's `FLY_ACCESS_TOKEN` and `VAULTEMORT_READ_TOKEN` (read access to
`hogvaults` and `vaultemort`, used to check out the `vendor/vaultemort` submodule).

The app deploys from `master` after tests pass.

## Persistent nodes

Each admin request syncs a fresh replica from peers into memory. Hogvaults
discards it when the request ends. To keep a vault online,
generate a member on the **Members** page with **Run a persistent node on this
server** ticked. Its `token` and `vaultemort.json` live in `<volume>/<member_id>/`, and
Hogvaults runs it whenever the machine is up.
The member has no grants, so it serves the encrypted vault without reading secrets.

## Ports

```text
state:
1337 - Hogvaults UI and backend, public HTTPS (internal: 8000)
```

Label edits join the Changes Queue and publish with secrets and grants. Labels are encrypted for vault admins and sync with the vault. See the [vault and queue specification](docs/vaultemort-rebuild-spec.md).
