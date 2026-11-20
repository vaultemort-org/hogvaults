#!/bin/bash

set -euo pipefail

worker_main() {
  local audit_log="${PERSISTENT_VOLUME_PATH}/audit/vault.json"
  local max_audit_log_bytes=1000000000 # 1 GB
  local audit_log_bytes

  while sleep 1h; do
    if [[ ! -f "$audit_log" ]]; then
      continue
    fi

    audit_log_bytes=$(stat -c %s "$audit_log")
    if (( audit_log_bytes < max_audit_log_bytes )); then
      continue
    fi

    mv -f "$audit_log" "$audit_log.previous"
    install -m 600 /dev/null "$audit_log"
    sv hup /run/app-services/vault
  done
}

##########################################################
# Main
##########################################################
main() {
  # The entrypoint sources this script to register the worker with runit.
  if [[ "${BASH_SOURCE[0]}" != "$0" ]]; then
    start_service rotate-vault-audits "bash $(realpath "${BASH_SOURCE[0]}")"
  else
    worker_main
  fi
}

##########################################################
# go!
##########################################################
main
