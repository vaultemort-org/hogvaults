#!/bin/bash
set -euo pipefail

##########################################################
# Supporting functions
##########################################################
upload_snapshot() {
  local snapshot=$1
  local key=$2
  aws s3 cp "$snapshot" "s3://$BUCKET_NAME/$key" \
    --endpoint-url https://fly.storage.tigris.dev --region auto --only-show-errors
}

: "${VAULT_TOKEN:?Set a token allowed to read sys/storage/raft/snapshot}"
: "${BUCKET_NAME:?Set BUCKET_NAME to the private Tigris bucket}"

umask 077
work_dir=$(mktemp -d)
trap 'rm -rf "$work_dir"' EXIT
snapshot="$work_dir/vault.snap"
timestamp="${VAULT_BACKUP_TIMESTAMP:-$(TZ=JST-9 date +%Y-%m-%d-%H-%M-%S)}"
key="vault/$timestamp-JST.gz"

vault operator raft snapshot save -address=http://127.0.0.1:8200 "$snapshot"
digest=$(sha256sum "$snapshot" | cut -d' ' -f1)
upload_snapshot "$snapshot" "$key"
echo "Backup uploaded: $key"
echo "Record separately from Tigris: http://127.0.0.1:8200 $key SHA256=$digest"
