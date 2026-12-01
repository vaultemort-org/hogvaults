#!/bin/bash

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")"

. ./bootstrap-steps/init.sh
setup_storage
. ./bootstrap-steps/start-vault.sh
. ./bootstrap-steps/start-vault-audit-api.sh
. ./bootstrap-steps/start-vault-proxy.sh
. ./bootstrap-steps/rotate-vault-audits.sh
. ./bootstrap-steps/schedule-vault-backups.sh
. ./bootstrap-steps/machine-health-check-alerting/machine-health-check-alerting.sh
wait -n
exit 1
