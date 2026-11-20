#!/bin/bash

set -euo pipefail

##########################################################
# Supporting functions
##########################################################
latest_backup_date() {
  # Before 03:00 JST, the most recent scheduled backup is yesterday's.
  TZ=JST-9 date -d '3 hours ago' +%F
}

backup_already_completed() {
  local state_file=$1
  local backup_date=$2
  if [[ ! -f "$state_file" ]]; then
    return 1
  fi

  local last_backup_date
  last_backup_date=$(<"$state_file")
  [[ ! "$last_backup_date" < "$backup_date" ]]
}

renew_backup_token() {
  VAULT_TOKEN="$VAULT_BACKUP_TOKEN" vault token renew -address=http://127.0.0.1:8200 >/dev/null
}

run_scheduled_backup() {
  local backup_date=$1

  # Reuse the same object key if we restart before recording success locally.
  VAULT_TOKEN="$VAULT_BACKUP_TOKEN" \
    VAULT_BACKUP_TIMESTAMP="$backup_date-03-00-00" \
    ./production-server-scripts/backup-database.sh
}

record_completed_backup() {
  local state_file=$1
  local backup_date=$2
  printf '%s\n' "$backup_date" > "$state_file.tmp"
  mv -f "$state_file.tmp" "$state_file"
}

wait_until_next_minute() {
  local now
  now=$(date +%s)
  sleep "$((60 - now % 60))"
}

start_backup_service() {
  if [[ -z "${VAULT_BACKUP_TOKEN:-}" ]]; then
    echo "Scheduled Vault backups disabled: set VAULT_BACKUP_TOKEN."
    return
  fi
  if [[ -z "${BUCKET_NAME:-}" ]]; then
    echo "Scheduled Vault backups disabled: set BUCKET_NAME."
    return
  fi

  start_service schedule-vault-backups "bash $(realpath "${BASH_SOURCE[0]}")"
}

worker_main() {
  local state_file="${PERSISTENT_VOLUME_PATH}/last-vault-backup"
  local backup_date
  umask 077

  while true; do
    backup_date=$(latest_backup_date)
    if backup_already_completed "$state_file" "$backup_date"; then
      wait_until_next_minute
      continue
    fi

    if ! renew_backup_token; then
      echo "Vault backup token renewal failed; retrying at the next minute." >&2
      wait_until_next_minute
      continue
    fi

    if run_scheduled_backup "$backup_date"; then
      record_completed_backup "$state_file" "$backup_date"
    else
      echo "Vault backup for $backup_date failed; retrying at the next minute." >&2
    fi
    wait_until_next_minute
  done
}

##########################################################
# Main
##########################################################
main() {
  if [[ "${BASH_SOURCE[0]}" != "$0" ]]; then
    start_backup_service
  else
    worker_main
  fi
}

##########################################################
# go!
##########################################################
main
