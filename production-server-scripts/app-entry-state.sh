#!/bin/sh

set -eu

. ./production-server-scripts/bootstrap-steps/init.sh
. ./production-server-scripts/bootstrap-steps/start-ui.sh
. ./production-server-scripts/bootstrap-steps/machine-health-check-alerting/machine-health-check-alerting.sh
. ./production-server-scripts/bootstrap-steps/runit-wrapping-wait.sh
