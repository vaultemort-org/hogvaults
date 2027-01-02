<p align="center">
  <img src="./.readmeAssets/hogvaults-logo.png" alt="Hogvaults logo" width="400" />
</p>

# Hogvaults

Hogvaults is the web UI for [Vaultemort](https://github.com/vaultemort-org/vaultemort). It runs Vaultemort under the hood compiled to WebAssembly, so signing, encryption, and decryption happen locally and your token never leaves the browser.

An experimental Tauri desktop build is also available for Linux and macOS, adding OS keyring storage so you can save and switch between multiple vault connections. Prebuilt binaries are available on [Hogvaults Releases](https://github.com/vaultemort-org/hogvaults/releases).

Full documentation: [vaultemort-org.github.io/docs](https://vaultemort-org.github.io/docs/#hv-overview).

## Sign in

Paste your `VAULTEMORT_TOKEN` to open a vault. Members decrypt only their granted paths; admins unlock the Secrets editor, Members manager, and Changes Queue. Reloading the browser tab clears the in-memory session.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./.readmeAssets/hogvaults-signin-dark.png" />
  <source media="(prefers-color-scheme: light)" srcset="./.readmeAssets/hogvaults-signin-light.png" />
  <img alt="Hogvaults sign-in screen" src="./.readmeAssets/hogvaults-signin-light.png" />
</picture>

## Secrets view

Secrets are grouped by directory path (such as `/app/` and `/staging/`). Values stay masked until revealed, and edits are staged into the Changes Queue rather than broadcast immediately.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./.readmeAssets/hogvaults-secrets-dark.png" />
  <source media="(prefers-color-scheme: light)" srcset="./.readmeAssets/hogvaults-secrets-light.png" />
  <img alt="Hogvaults Secrets view" src="./.readmeAssets/hogvaults-secrets-light.png" />
</picture>

## Members view

Inspect member node IDs, see which peers are currently online, attach admin-encrypted human labels, generate new member tokens, add or revoke path read grants, and create persistent nodes (in the web version) to keep the vault available on the mesh.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./.readmeAssets/hogvaults-members-dark.png" />
  <source media="(prefers-color-scheme: light)" srcset="./.readmeAssets/hogvaults-members-light.png" />
  <img alt="Hogvaults Members view" src="./.readmeAssets/hogvaults-members-light.png" />
</picture>

## Review queue

Every secret edit, member grant, or label and note change lands in the right-hand Changes Queue before signing.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./.readmeAssets/hogvaults-queue-dark.png" />
  <source media="(prefers-color-scheme: light)" srcset="./.readmeAssets/hogvaults-queue-light.png" />
  <img alt="Hogvaults Changes Queue" src="./.readmeAssets/hogvaults-queue-light.png" />
</picture>

## Labels & notes

Hogvaults stores human-readable context directly inside the signed vault using Vaultemort's encrypted metadata map, with no external database required:

- **Member labels**: assign readable names (such as `prod-api-1` or `github-ci`) to raw Ed25519 node IDs across the Members and Secrets views.
- **Secret notes**: attach descriptions or rotation notes to individual secrets.
- **Custom fields**: store additional per-member or per-secret admin metadata alongside the vault.

## Credential rotation

> [!WARNING]
> 3rd-party credential rotation is an experimental feature and may change between releases.

Rotate secrets for supported providers (such as Fly.io and PlanetScale) using an admin-only provider API token stored in the vault.

The guided flow mints a new token on the 3rd-party provider, publishes it in Vaultemort so members reload their apps, and revokes the previous token on the provider during the next rotation.

## Self-host & local development

Clone `vaultemort-org/hogvaults` with its `vendor/vaultemort` submodule and run the Dockerized development environment:

```sh
git clone --recurse-submodules https://github.com/vaultemort-org/hogvaults.git
cd hogvaults
./scripts/run-dev-env-docker.sh shell ./scripts/run-dev-env.sh
# Open http://localhost:3000
```
