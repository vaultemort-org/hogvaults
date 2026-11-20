#!/bin/bash

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")"

fly_config="../fly.production.toml"
fly ssh console --config "$fly_config" --process-group state --pty -C /usr/app/production-server-scripts/unseal-vault.sh
