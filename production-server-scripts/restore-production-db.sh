#!/bin/bash

# Emergency restore of the production Vault from a Raft snapshot.

set -euo pipefail

tigris=(--endpoint-url https://fly.storage.tigris.dev --region auto)

run_restore() {
  local backup="$1"
  local snapshot="$2"

  vault operator raft snapshot restore -address=http://127.0.0.1:8200 "$snapshot"

  echo ""
  echo "Vault restored from $backup"
}

##########################################################
# Supporting functions
##########################################################
fetch_backups() {
  aws s3 ls "s3://$BUCKET_NAME/vault/" "${tigris[@]}" \
    | awk '/(-JST\.gz|\.snap)$/ { print $4 }' \
    | sort -r
}

select_backup() {
  local backups="$1"
  local backup
  local PS3="Backup to restore: "

  echo "" >&2
  select backup in $backups; do
    if [ -n "$backup" ]; then
      echo "$backup"
      return
    fi
  done
  return 1
}

read_checksum() {
  local backup="$1"
  local checksum

  echo "" >&2
  read -r -p "SHA256 recorded for $backup: " checksum
  if [[ ! "$checksum" =~ ^[[:xdigit:]]{64}$ ]]; then
    echo "Invalid SHA256" >&2
    return 1
  fi
  echo "$checksum"
}

download_backup() {
  local backup="$1"
  local checksum="$2"
  local snapshot="$3"

  echo "Downloading $backup..."
  aws s3 cp "s3://$BUCKET_NAME/vault/$backup" "$snapshot" "${tigris[@]}" --only-show-errors

  if ! echo "$checksum  $snapshot" | sha256sum --check --status; then
    echo "Snapshot does not match the recorded SHA256" >&2
    return 1
  fi

  vault operator raft snapshot inspect "$snapshot"
}

confirm_restore() {
  local backup="$1"
  local answer

  echo "" >&2
  read -r -p "Replace Vault data at http://127.0.0.1:8200 with $backup? Type yes to confirm: " answer
  [ "$answer" = "yes" ]
}

authenticate() {
  if vault token lookup -address=http://127.0.0.1:8200 > /dev/null 2>&1; then
    return
  fi

  read -r -s -p "Vault token allowed to restore snapshots: " VAULT_TOKEN
  echo ""
  export VAULT_TOKEN
}

##########################################################
# Main
##########################################################
main() {
  local backups
  local backup
  local checksum

  : "${BUCKET_NAME:?Set BUCKET_NAME to the private Tigris bucket}"

  echo "Fetching the list of backups..."
  backups="$(fetch_backups)"

  if [ -z "$backups" ]; then
    echo "No backups found" >&2
    return 1
  fi

  backup="$(select_backup "$backups")"
  checksum="$(read_checksum "$backup")"

  umask 077
  work_dir="$(mktemp -d)"
  trap 'rm -rf "$work_dir"' EXIT

  download_backup "$backup" "$checksum" "$work_dir/vault.snap"

  if ! confirm_restore "$backup"; then
    echo "Aborted"
    return 1
  fi

  authenticate
  run_restore "$backup" "$work_dir/vault.snap"
}

##########################################################
# go!
##########################################################
main
