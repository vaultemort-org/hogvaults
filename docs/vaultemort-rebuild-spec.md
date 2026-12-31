# Hogvaults Vaultemort Rebuild Specification

## Architecture
- Rebuild Hogvaults from HashiCorp Vault wrapper to a Rust + React web app powered by `vaultemort-org/vaultemort` (Ed25519-signed, `age`-encrypted secrets over Iroh P2P mesh).
- Consume `vaultemort` as a Rust library via git submodule at `vendor/vaultemort` (`path = "vendor/vaultemort"` in `Cargo.toml`); Fly remote builders need zero GitHub tokens.
- Single Rust binary (`hogvaults`, Axum) serving API + static React 19 / Vite SPA; drop HashiCorp Vault, `backend-audits`, Caddy, Serf, and runit.
- Single Fly.io machine (`app = "hogvaults"`, `shared-cpu-1x`) with one persistent volume at `/mnt/persistent_volume`. The machine stays running (`auto_stop_machines = "off"`) so persistent nodes stay online.

Setting or clearing a label adds a Changes Queue block, including when generating a member. Approve & Publish signs labels, grants, and secrets together.

Member labels are encrypted for the current vault admins, signed, and replicated with the vault. A member with access to `/` cannot decrypt labels.

## Stateless admin requests
- The backend is stateless for admins. Each request syncs a new in-memory replica from peers, checks the admin grant on that replica, and uses it for the rest of the request. No request replica is written to disk or reused across requests.
- A sync reaches the peers listed in the admin token plus this server's persistent nodes of the same vault. If no peer answers, the request fails.
- Publishing: sync a replica → apply the queued operations against the expected version (`409` if it moved) → sign and push → wait until a synced peer reports the exact hash of the signed bytes it accepted. If the replica accepts a different revision, publish returns `409`. If no peer confirms before the deadline, the request replica is still discarded. Reload from peers before retrying.
- One-shot and interval peers stay available for up to one second after sync to serve confirmation requests. A document stream close error alone cannot confirm a publication; the peer must still return the exact hash.

## Persistent Nodes
- Any member can run as a persistent node on this server: tick **Run a persistent node on this server** when generating it.
- The node is an ordinary member with no grants, so it stores and serves the encrypted vault but cannot decrypt secrets.
- Volume layout:
  - `/mnt/persistent_volume/<member_id>/token` (`0600`): the node token.
  - `/mnt/persistent_volume/<member_id>/vaultemort.json`: its signed, encrypted vault. An empty `vaultemort.json.lock` file coordinates access.
- For nodes using the old directory layout, stop Hogvaults before upgrading. In each node folder, copy the contents of `vault/vaultemort.json` to a new regular file named `vaultemort.json` with mode `0600`. Follow the old symlink when copying; the new vault file must not be a symlink.
- Hogvaults starts one in-process live agent per node folder on boot and stops them on shutdown. A new node receives the vault on the admin's next reload or publish.
- Only persistent nodes from the signed-in token's topic are listed or removable. Removal requires confirmation and deletes the local token and replica, not the vault's grants.
- Every new member token includes the root ID and inherits the admin token's peer list. Running a persistent node does not change that list.
- When this server has persistent nodes for the vault, their IDs are included by default. Uncheck the option to skip adding them. Adding the signed-in admin ID is off by default. Duplicate IDs are removed and the root ID appears only once. Peering grants no secret access.

## Authentication & Security
- Admin-only UI login using `VAULTEMORT_TOKEN` (admin or root token); kept in browser memory only (cleared on reload) and sent per request via `x-hogvaults-token`.
- Backend never persists admin tokens; the synced replica lives in memory for one request.
- Sign in with a delegated admin token while the root agent is the only peer: two endpoints with the same key cannot connect.
- No admin management in UI (adding/removing admins is root-only in Vaultemort).

## Backend API
- `GET /health`: liveness check.
- `GET /api/vault`: sign in / reload; returns decrypted secrets, `(admins_version, version)`, members grouped by path, admin-only member labels, and the vault's persistent node IDs.
- `POST /api/publish`: ordered `operations[]` (`set`, `delete`, `add_member`, `remove_member`, `set_label`, `remove_label`) + expected version. `add_member` and `remove_member` take `path` (e.g. `/app/`) and `id`. Returns `409 Conflict` when stale or when the replica accepted another revision.
- `POST /api/members/generate`: new member ID and one-time token; options `persistent`, `peer_with_admin`, `peer_with_persistent_nodes`.
- `DELETE /api/nodes/{id}`: stop and delete a persistent node in the admin's topic. Reject labeled nodes until label removal is published.

## Frontend UI / UX (Vercel-Minimal, React 19 + Vite)
- Reuse existing Hogvaults header/footer layout, Geist typography, light/dark theme toggle, and i18n foundation. Follow system theme changes immediately. A manual choice persists across reloads until the next system theme change.
- Header displays the loaded vault version, a **Reload** button, and tabs: `Secrets`, `Members`, `Guides`.
- **Secrets tab**:
  - Search input filtering by path or secret name.
  - Collapsible directory groups by parent path (`/`, `/app/`, `/app/prod/`), sorted alphabetically, with quick-add per group.
  - Single-line secret values, masked by default (`••••••`) with per-row eye toggle and copy button.
  - Inline edit (queues change), delete button (queues removal), and `+ New Secret` modal with autocomplete for existing paths, a secret name, and a value (queues addition).
  - Queued edits to existing secrets stay purple until cleared or published.
  - The count beside a secret lists distinct readers from the loaded vault, including inherited grants. Hover or focus it for labels and node IDs.
- **Members tab**:
  - Persistent nodes on this server with editable labels even without a path grant, a copyable ID and a trash button. A saved or queued label blocks removal.
  - Member grants grouped by path with queued label edits and copyable `EndpointId`.
  - `+ Generate Member` modal displaying one-time `VAULTEMORT_TOKEN` with an optional path to queue `AddMember`, plus the persistent-node and token-peer checkboxes.
  - `+ Grant Access` and `Revoke` push `AddMember` / `RemoveMember` blocks into the same physics queue.
- **Physics Queue Sidebar (Desktop right panel / Mobile bottom sheet)**:
  - `SetLabel` and `RemoveLabel` use the member ID and never grant secret access.
  - Ordered list of queued operations (no deduplication; Vaultemort applies operations sequentially).
  - Each queued item drops from the top and stacks with realistic physics bounce: green = add, purple = update, red = remove (secrets, labels, and member grants).
  - Individual blocks can be removed manually (`×`), letting blocks above settle and recomputing list highlights.
  - `Clear Queue` button remains active whenever changes are queued.
  - `Approve & Publish` opens a confirmation modal summarizing all queued changes; the modal stays open until publishing and the follow-up sync finish. Published blocks then clear with a staggered physics exit animation.
- **Notifications**: Top-right toasts show an eight-second progress line. Sync shows a spinner and moving diagonal stripes along the bottom edge until the request finishes.
- **Stale-Vault Detection**:
  - A `409` from publish shows a top alert banner, disables `Approve & Publish`, preserves the queue, and keeps `Clear Queue` and `Reload Latest` active.

## Deployment & CI
- Recreate Fly app cleanly as `hogvaults` (removing old misnamed app).
- GitHub Actions deploy workflow checks out `vendor/vaultemort` submodule using a fine-grained read-only PAT (`VAULTEMORT_READ_TOKEN`).

## Follow-ups
- Decide which vaults may run persistent nodes on this server; today any vault admin who can sign in can create one.
