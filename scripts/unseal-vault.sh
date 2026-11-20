#!/bin/bash

set -euo pipefail

bitwarden_status=$(bw status | jq -r '.status')
if [[ "$bitwarden_status" == locked ]]; then
  session=$(bw unlock --raw)
else
  session=$(bw login --raw)
fi

trap 'bw lock >/dev/null' EXIT

BW_SESSION="$session" node "$(dirname "${BASH_SOURCE[0]}")/support/vault/unseal-vault.mjs" "$@"
