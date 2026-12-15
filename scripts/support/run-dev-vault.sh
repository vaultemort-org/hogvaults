#!/bin/bash
# Creates a local dev vault on first run, prints its tokens, and keeps it online.

set -euo pipefail

vault_dir=/usr/app/.tmp/vault
vault_file=/var/lib/vaultemort/vaultemort.json
root_env=$vault_dir/root.env
admin_env=$vault_dir/admin.env

value() {
  grep "^$1=" "$2" | cut -d= -f2-
}

mkdir -p "$vault_dir"
umask 077

if [ ! -f "$root_env" ] && [ -f "$vault_file" ]; then
  echo "Found .tmp/vault/cli/vaultemort.json but no .tmp/vault/root.env." >&2
  echo "Save the vault's root ID= and VAULTEMORT_TOKEN= lines there, or delete .tmp/vault/cli to start fresh." >&2
  exit 1
fi

if [ ! -f "$root_env" ]; then
  vaultemort generate-admin > "$root_env.partial"
  mv "$root_env.partial" "$root_env"
fi

root_id=$(value ID "$root_env")
root_token=$(value VAULTEMORT_TOKEN "$root_env")

if [ ! -f "$vault_file" ]; then
  VAULTEMORT_TOKEN=$root_token vaultemort publish --no-confirm
fi

if [ ! -f "$admin_env" ]; then
  VAULTEMORT_TOKEN=$root_token vaultemort generate-admin > "$admin_env.partial"
  VAULTEMORT_TOKEN=$root_token vaultemort add-admin "$(value ID "$admin_env.partial")"
  mv "$admin_env.partial" "$admin_env"
fi

admin_id=$(value ID "$admin_env")
admin_token=$(value VAULTEMORT_TOKEN "$admin_env")

echo "--------------------------------------------------------"
echo "root ID:     $root_id"
echo "root token:  $root_token"
echo "--------------------------------------------------------"
echo "admin ID:    $admin_id"
echo "admin token: $admin_token"
echo "--------------------------------------------------------"
echo "starting vaultemort agent"
VAULTEMORT_TOKEN=$root_token exec vaultemort agent
