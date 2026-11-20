#!/bin/bash

set -euo pipefail

export VAULT_ADDR="${DEMO_VAULT_ADDR:?Set DEMO_VAULT_ADDR}"

umask 077
mkdir -p /run/vaultemort-demo
printf '%s' "${DEMO_VAULT_TOKEN:?Set DEMO_VAULT_TOKEN in Fly secrets}" > /run/vaultemort-demo/token
unset DEMO_VAULT_TOKEN

exec vault agent -config=/usr/app/production-server-scripts/demo-agent.hcl
