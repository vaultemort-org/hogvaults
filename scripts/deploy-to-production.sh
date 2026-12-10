#!/bin/bash

# stop on error
set -eo pipefail

main() {
  local process_group="${1:-app}"
  local deployment_strategy="${2:-bluegreen}"

  case "$process_group/$deployment_strategy" in
    app/bluegreen|app/immediate)
      deploy_group app "$deployment_strategy"
      ;;

    state/bluegreen)
      deploy_group state rolling
      restart_app_machines
      printf '\nState deployed. Unseal Vault through the private operator connection.\n'
      ;;

    *)
      echo "Usage: $0 [app|state] [bluegreen|immediate] (strategy is app-only)" >&2
      exit 1
      ;;
  esac
}

##########################################################
# Supporting functions
##########################################################
deploy_group() {
  local group="$1"
  local strategy="$2"

  DOCKER_BUILDKIT=false \
  fly_cmd deploy \
    --no-cache \
    --process-groups "$group" \
    --strategy "$strategy" \
    --ha=false
}

restart_app_machines() {
  local machine_ids
  local machine_id

  machine_ids="$(
    fly_cmd machine list --json \
      | jq -r '.[] | select(.config.metadata.fly_process_group == "app") | .id'
  )"

  for machine_id in $machine_ids; do
    fly_cmd machine restart "$machine_id"
  done
}

fly_cmd() {
  if [ -n "${FLY_ACCESS_TOKEN:-}" ]; then
    fly "$@" --config fly.production.toml --access-token "$FLY_ACCESS_TOKEN"
  else
    fly "$@" --config fly.production.toml
  fi
}

##########################################################
##########################################################
main "$@"
