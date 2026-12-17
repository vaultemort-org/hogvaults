#!/bin/bash
# Run inside the dev shell: ./scripts/run-dev-env-docker.sh shell ./scripts/run-dev-env.sh

set -euo pipefail

cd "$(dirname "$0")/.."

if ! command -v nodemon >/dev/null || ! command -v concurrently >/dev/null; then
  echo "nodemon or concurrently not found. Run this inside the dev shell:" >&2
  echo "  ./scripts/run-dev-env-docker.sh shell ./scripts/run-dev-env.sh" >&2
  exit 1
fi

# CI lets pnpm recreate the node_modules volume without asking.
CI=true pnpm --dir src/frontend install --frozen-lockfile

build_wasm="wasm-pack --log-level warn build src/wasm-vaultemort-adapter --target web --out-dir ../frontend/src/wasm --dev"

exec concurrently --kill-others --pad-prefix --names vault,backend,wasm,frontend --prefix-colors yellow,blue,magenta,green \
  "./scripts/support/run-dev-vault.sh" \
  "nodemon --legacy-watch --quiet --signal SIGTERM --ext rs,toml,lock --watch src/backend --watch vendor/vaultemort/src --watch vendor/vaultemort/Cargo.toml --watch Cargo.toml --watch Cargo.lock --exec 'cargo run --locked'" \
  "nodemon --legacy-watch --quiet --on-change-only --ext rs,toml,lock --watch src/wasm-vaultemort-adapter/src --watch src/wasm-vaultemort-adapter/Cargo.toml --watch src/wasm-vaultemort-adapter/Cargo.lock --watch vendor/vaultemort/src --watch vendor/vaultemort/Cargo.toml --exec '$build_wasm'" \
  "$build_wasm && pnpm --dir src/frontend dev"
