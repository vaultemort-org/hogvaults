#!/bin/bash

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")"

. ./bootstrap-steps/init.sh
. ./bootstrap-steps/start-ui.sh
. ./bootstrap-steps/machine-health-check-alerting/machine-health-check-alerting.sh
wait -n
exit 1
