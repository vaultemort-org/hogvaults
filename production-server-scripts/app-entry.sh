#!/bin/bash

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")"

. ./bootstrap-steps/init.sh
. ./bootstrap-steps/start-ui.sh
wait -n
exit 1
