#!/bin/bash

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")"

##########################################################
# Target the Fly app from the config
##########################################################
if [[ $# -ne 0 ]]; then
  echo "Usage: $0 (app is set in fly.production.toml)" >&2
  exit 1
fi
if ! command -v jq >/dev/null; then
  echo "jq is required where this script runs." >&2
  exit 1
fi

fly_config="../fly.production.toml"
ssh=(fly ssh console --config "$fly_config" --process-group state -C)
# Authenticated commands read the token from stdin, not from command arguments.
vault='bash -ec '\''IFS= read -r VAULT_TOKEN; export VAULT_TOKEN; exec vault "$@"'\'' vault'

##########################################################
# Initialize and unlock Vault
##########################################################
vault_initialized=$("${ssh[@]}" 'curl -fsS http://127.0.0.1:8200/v1/sys/init' | jq -r '.initialized')
if [[ "$vault_initialized" == true ]]; then
  echo "Vault already initialized."
elif [[ "$vault_initialized" == false ]]; then
  echo "Save the unseal shares and initial root token outside this Machine."
  "${ssh[@]}" 'vault operator init -address=http://127.0.0.1:8200'
else
  echo "Could not determine whether Vault is initialized." >&2
  exit 1
fi
./unseal-vault.sh

##########################################################
# Read setup credentials
##########################################################
setup_token=${VAULT_TOKEN:-}
if [[ -z "$setup_token" ]]; then
  IFS= read -rsp "Vault setup token: " setup_token
  printf '\n'
fi
if [[ -z "$setup_token" ]]; then
  echo "A Vault setup token is required." >&2
  exit 1
fi

IFS= read -rsp "Password for vaultemort-admin: " password
printf '\n'
if [[ -z "$password" ]]; then
  echo "A password is required." >&2
  exit 1
fi

##########################################################
# Configure audit devices
##########################################################
audit_devices=$("${ssh[@]}" "$vault audit list -address=http://127.0.0.1:8200 -format=json" <<< "$setup_token")
audit_path=/mnt/persistent_volume/audit/vault.json

file_audit_enabled=$(jq 'has("file/")' <<< "$audit_devices")
file_audit_matches_destination=$(jq --arg path "$audit_path" '.["file/"] | .type == "file" and .options.file_path == $path' <<< "$audit_devices")

if [[ "$file_audit_enabled" == false ]]; then
  "${ssh[@]}" "$vault audit enable -address=http://127.0.0.1:8200 -path=file file file_path=$audit_path mode=0600" <<< "$setup_token"
elif [[ "$file_audit_matches_destination" != true ]]; then
  echo "The existing file/ audit device does not write to $audit_path." >&2
  exit 1
fi

platform_audit_enabled=$(jq 'has("platform/")' <<< "$audit_devices")
platform_audit_writes_to_stdout=$(jq '.["platform/"] | .type == "file" and .options.file_path == "stdout"' <<< "$audit_devices")

if [[ "$platform_audit_enabled" == false ]]; then
  "${ssh[@]}" "$vault audit enable -address=http://127.0.0.1:8200 -path=platform file file_path=stdout" <<< "$setup_token"
elif [[ "$platform_audit_writes_to_stdout" != true ]]; then
  echo "The existing platform/ audit device does not write to stdout." >&2
  exit 1
fi

##########################################################
# Configure the secrets engine and login method
##########################################################
apps_mount=$("${ssh[@]}" "$vault secrets list -address=http://127.0.0.1:8200 -format=json" <<< "$setup_token" | jq '.["apps/"]')
apps_mount_is_kv_v2=$(jq '.type == "kv" and .options.version == "2"' <<< "$apps_mount")

if [[ "$apps_mount" == null ]]; then
  "${ssh[@]}" "$vault secrets enable -address=http://127.0.0.1:8200 -path=apps kv-v2" <<< "$setup_token"
elif [[ "$apps_mount_is_kv_v2" != true ]]; then
  echo "The existing apps/ mount is not KV v2." >&2
  exit 1
fi

userpass_enabled=$("${ssh[@]}" "$vault auth list -address=http://127.0.0.1:8200 -format=json" <<< "$setup_token" | jq 'has("userpass/")')
if [[ "$userpass_enabled" == false ]]; then
  "${ssh[@]}" "$vault auth enable -address=http://127.0.0.1:8200 userpass" <<< "$setup_token"
fi

##########################################################
# Set up the admin account
##########################################################
{
  printf '%s\n' "$setup_token"
  cat <<'HCL'
path "apps/data/*" {
  capabilities = ["create", "read", "update", "delete"]
}

path "apps/metadata" {
  capabilities = ["list"]
}

path "apps/metadata/*" {
  capabilities = ["create", "read", "update", "list", "delete"]
}

path "sys/policies/acl/vaultemort-*" {
  capabilities = ["create", "read", "update"]
}

path "auth/token/create" {
  capabilities = ["create", "update", "sudo"]
}

path "auth/token/revoke-accessor" {
  capabilities = ["update"]
}

path "auth/token/accessors" {
  capabilities = ["list", "sudo"]
}

path "auth/token/lookup-accessor" {
  capabilities = ["update"]
}

path "sys/audit-hash/file" {
  capabilities = ["update"]
}
HCL
} | "${ssh[@]}" "$vault policy write -address=http://127.0.0.1:8200 vaultemort-admin -"

printf '%s\n%s' "$setup_token" "$password" | "${ssh[@]}" "$vault write -address=http://127.0.0.1:8200 auth/userpass/users/vaultemort-admin password=- policies=vaultemort-admin token_ttl=1h token_max_ttl=8h"
unset password

##########################################################
# Set up the backup identity
##########################################################
{
  printf '%s\n' "$setup_token"
  cat <<'HCL'
path "sys/storage/raft/snapshot" {
  capabilities = ["read"]
}

path "auth/token/renew-self" {
  capabilities = ["update"]
}
HCL
} | "${ssh[@]}" "$vault policy write -address=http://127.0.0.1:8200 vaultemort-backup -"

issue_backup_token=
if ! read -r -p "Issue an automatically renewed backup token for Fly secrets? [y/N] " issue_backup_token; then
  issue_backup_token=
fi
if [[ "$issue_backup_token" == [yY] ]]; then
  backup_token=$("${ssh[@]}" "$vault token create -address=http://127.0.0.1:8200 -display-name=vault-backup -policy=vaultemort-backup -no-default-policy -orphan -period=720h -format=json" <<< "$setup_token" | jq -er '.auth.client_token | strings | select(length > 0)')
  printf 'VAULT_BACKUP_TOKEN=%s\n' "$backup_token"
  unset backup_token
fi
unset setup_token

##########################################################
# Publish readiness
##########################################################
"${ssh[@]}" 'sh -c '\''touch "${PERSISTENT_VOLUME_PATH}/public-ready"'\'''
echo "Vaultemort is configured. Sign in with your Vault username and password."

##########################################################
# Save the backup token in Fly Secrets
##########################################################
IFS= read -rsp "Paste the backup token value for Fly Secrets (Enter to skip): " backup_token
printf '\n'
if [[ -n "$backup_token" ]]; then
  printf 'VAULT_BACKUP_TOKEN=%s\n' "$backup_token" | fly secrets import --stage --config "$fly_config"
  unset backup_token

  echo "Applying Fly secrets and restarting the Machine..."
  fly secrets deploy --config "$fly_config"

  echo "Waiting for Vault to respond after the restart..."
  vault_reachable=false
  for ((attempt = 0; attempt < 30; attempt++)); do
    if "${ssh[@]}" 'curl -fsS --max-time 2 http://127.0.0.1:8200/v1/sys/seal-status' >/dev/null 2>&1; then
      vault_reachable=true
      break
    fi
    sleep 2
  done
  if [[ "$vault_reachable" != true ]]; then
    echo "Vault did not respond after the restart. Check the Fly logs before trying to unseal." >&2
    exit 1
  fi

  echo "Enter your original unseal shares to unlock Vault again."
  ./unseal-vault.sh
fi
unset backup_token
